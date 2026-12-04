//! The builtin tools and `LocalExecEnv` against a real temporary workspace.

use std::env;
use std::error::Error;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use lemma_engine::tool::{CancelToken, CommandStop, LocalExecEnv, Tool, ToolError};
use serde_json::{Value, json};
use tokio::time;
use uuid::Uuid;

type TestResult = Result<(), Box<dyn Error>>;

/// Prints `started`, then waits far longer than any test timeout.
#[cfg(windows)]
const STARTED_THEN_WAITS: &str = "echo started&& ping -n 60 127.0.0.1 >nul";
#[cfg(not(windows))]
const STARTED_THEN_WAITS: &str = "echo started; sleep 60";

struct Workspace(PathBuf);

impl Workspace {
    fn new() -> Result<Self, Box<dyn Error>> {
        let root = env::temp_dir().join(format!("lemma-tool-test-{}", Uuid::new_v4()));
        fs::create_dir_all(&root)?;
        Ok(Self(root))
    }

    async fn env(&self) -> io::Result<LocalExecEnv> {
        LocalExecEnv::open(&self.0, CancelToken::new()).await
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

async fn run(env: &LocalExecEnv, name: &str, args: Value) -> Result<Value, ToolError> {
    let tools = [Tool::ReadFile, Tool::WriteFile, Tool::Bash];
    let tool = tools.iter().find(|tool| tool.name() == name).ok_or(ToolError::Validation(format!("no tool {name}")))?;
    tool.execute(args, env).await
}

async fn assert_outside(env: &LocalExecEnv, path: &Path) {
    let read = env.read_file(path).await;
    assert!(matches!(read, Err(ToolError::Validation(_))), "read {path:?}: {read:?}");
    let write = env.write_file(path, "x").await;
    assert!(matches!(write, Err(ToolError::Validation(_))), "write {path:?}: {write:?}");
}

/// Links `link` to the directory `target`; on Windows a junction, which needs no privilege.
#[cfg(unix)]
fn link_dir(target: &Path, link: &Path) -> io::Result<()> {
    use std::os::unix::fs::symlink;
    symlink(target, link)
}

#[cfg(windows)]
fn link_dir(target: &Path, link: &Path) -> io::Result<()> {
    use std::process::{Command, Stdio};
    let status =
        Command::new("cmd").args(["/C", "mklink", "/J"]).arg(link).arg(target).stdout(Stdio::null()).status()?;
    if status.success() { Ok(()) } else { Err(io::Error::other(format!("mklink /J exited with {status}"))) }
}

#[tokio::test]
async fn files_stay_inside_the_root() -> TestResult {
    let workspace = Workspace::new()?;
    let outside = Workspace::new()?;
    fs::write(outside.0.join("secret.txt"), "secret")?;
    fs::create_dir(outside.0.join("gone"))?;
    link_dir(&outside.0, &workspace.0.join("out"))?;
    link_dir(&outside.0.join("gone"), &workspace.0.join("dangling"))?;
    fs::remove_dir(outside.0.join("gone"))?;
    let env = workspace.env().await?;
    let absolute_outside = outside.0.join("absolute.txt");

    let escapes = ["../x.txt", "a/../../x.txt", "out/secret.txt", "out/new.txt", "dangling"];
    for path in escapes.iter().map(Path::new).chain([absolute_outside.as_path()]) {
        assert_outside(&env, path).await;
    }
    let written = ["absolute.txt", "new.txt", "gone"].iter().filter(|name| outside.0.join(name).exists()).count();
    assert_eq!(written, 0, "nothing is written outside the root");

    env.write_file(&workspace.0.join("notes").join("a.txt"), "hello").await?;
    assert_eq!(env.read_file(Path::new("notes/a.txt")).await?, "hello", "an absolute path inside the root");
    env.write_file(Path::new("./notes/./day/a.txt"), "day").await?;
    let created = fs::read_to_string(workspace.0.join("notes").join("day").join("a.txt"))?;
    assert_eq!((created.as_str(), env.read_file(Path::new("notes/day/a.txt")).await?.as_str()), ("day", "day"));
    if cfg!(windows) {
        let upper = PathBuf::from(env.root().to_string_lossy().to_uppercase());
        env.write_file(&upper.join("case.txt"), "x").await?;
        assert!(workspace.0.join("case.txt").exists(), "a root spelled in another letter case is the same root");
    }
    Ok(())
}

#[tokio::test]
async fn file_and_spawn_failures_are_execution_errors_that_say_what_failed() -> TestResult {
    let workspace = Workspace::new()?;
    let env = workspace.env().await?;
    env.write_file(Path::new("file.txt"), "x").await?;
    fs::create_dir(workspace.0.join("dir"))?;
    let removed = Workspace::new()?;
    let without_root = removed.env().await?;
    fs::remove_dir_all(&removed.0)?;

    let failures = [
        (env.read_file(Path::new("missing.txt")).await.err(), "execution error: read missing.txt: "),
        (env.write_file(Path::new("file.txt/inner.txt"), "x").await.err(), "execution error: create dirs for file.txt"),
        (env.write_file(Path::new("dir"), "x").await.err(), "execution error: write dir: "),
        (run(&without_root, "bash", json!({ "command": "echo out" })).await.err(), "execution error: spawn command: "),
    ];
    for (failure, prefix) in failures {
        let message = failure.as_ref().map(ToString::to_string);
        assert!(matches!(failure, Some(ToolError::Execution(_))), "{prefix}: {failure:?}");
        assert!(message.is_some_and(|message| message.starts_with(prefix)), "{prefix}: {failure:?}");
    }
    let missing = env::temp_dir().join(format!("missing-{}", Uuid::new_v4()));
    let opened = LocalExecEnv::open(&missing, CancelToken::new()).await;
    assert!(opened.is_err(), "an environment over a missing root: {opened:?}");
    Ok(())
}

#[tokio::test]
async fn commands_run_in_the_root_and_report_their_exit_code_and_output() -> TestResult {
    let workspace = Workspace::new()?;
    let env = workspace.env().await?;
    env.write_file(Path::new("marker.txt"), "here").await?;

    let result = env.exec_command("echo out&& echo err 1>&2&& exit 3", Duration::from_secs(30)).await?;
    let printed = env
        .exec_command(if cfg!(windows) { "type marker.txt" } else { "cat marker.txt" }, Duration::from_secs(30))
        .await?;

    let reported = (result.exit_code, result.stdout.trim(), result.stderr.trim(), result.stop);
    assert_eq!(reported, (Some(3), "out", "err", None), "{result:?}");
    assert_eq!((printed.exit_code, printed.stdout.as_str()), (Some(0), "here"), "runs in the root: {printed:?}");
    Ok(())
}

#[tokio::test]
async fn commands_stop_with_their_output_so_far_on_timeout_or_cancellation() -> TestResult {
    let workspace = Workspace::new()?;
    let started = Instant::now();
    let ran = run(&workspace.env().await?, "bash", json!({ "command": STARTED_THEN_WAITS, "timeout": 1 })).await?;
    assert!(started.elapsed() < Duration::from_secs(30), "the process tree stopped");
    assert_eq!(
        (&ran["stopped"], ran["stdout"].as_str().map(str::trim)),
        (&json!("timed out after 1 s"), Some("started"))
    );

    let cancel = CancelToken::new();
    let env = LocalExecEnv::open(&workspace.0, cancel.clone()).await?;
    tokio::spawn(async move {
        time::sleep(Duration::from_millis(500)).await;
        cancel.cancel();
    });
    let result = env.exec_command(STARTED_THEN_WAITS, Duration::from_secs(60)).await?;
    assert_eq!((result.stop, result.stdout.trim()), (Some(CommandStop::Aborted), "started"), "{result:?}");

    if cfg!(unix) {
        let started = Instant::now();
        let ignored = env.exec_command("trap '' TERM; sleep 60", Duration::from_secs(1)).await;
        assert!(started.elapsed() < Duration::from_secs(30), "killed after the grace period");
        assert_eq!(ignored?.stop, Some(CommandStop::TimedOut(Duration::from_secs(1))), "a command ignoring SIGTERM");
    }
    Ok(())
}

#[tokio::test]
async fn the_builtin_tools_validate_their_arguments_and_run_in_the_root() -> TestResult {
    let workspace = Workspace::new()?;
    let env = workspace.env().await?;
    let tools = [Tool::ReadFile, Tool::WriteFile, Tool::Bash];
    assert_eq!(tools.each_ref().map(Tool::name), ["read_file", "write_file", "bash"], "offer order");
    for tool in &tools {
        let spec = tool.spec();
        assert_eq!((spec.name.as_str(), &spec.parameters["type"]), (tool.name(), &json!("object")), "{tool:?}");
    }

    let written = run(&env, "write_file", json!({ "path": "a.txt", "content": "text" })).await?;
    let read = run(&env, "read_file", json!({ "path": "a.txt" })).await?;
    let ran = run(&env, "bash", json!({ "command": "echo ran" })).await?;
    assert_eq!((written, read), (json!({ "success": true }), json!("text")), "write and read results");
    assert_eq!(ran, json!({ "exit_code": 0, "stdout": ran["stdout"], "stderr": "" }), "bash result without a stop");
    assert_eq!(ran["stdout"].as_str().map(str::trim), Some("ran"), "bash stdout");

    for (name, args) in [
        ("bash", json!({})),
        ("bash", json!({ "command": "echo x", "timeout": 0 })),
        ("bash", json!({ "command": "echo x", "timeout": 3601 })),
        ("read_file", json!({ "file": "a.txt" })),
        ("write_file", json!({ "path": "a.txt" })),
    ] {
        let rejected = run(&env, name, args.clone()).await;
        assert!(matches!(rejected, Err(ToolError::Validation(_))), "{name} {args}: {rejected:?}");
    }
    Ok(())
}
