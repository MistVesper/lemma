//! The builtin tools and `LocalExecEnv` against a real temporary workspace.

use std::collections::BTreeSet;
use std::env;
use std::error::Error;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use lemma_exec::tool::{
    CancelToken, CommandStop, ExecCommandResult, ExecEnv, ExecEnvironment, HostDirectoryError,
    LocalExecEnv, ReadFileTool, ShellTool, ToolError, ToolOutput, ToolRegistry, WriteFileTool,
    list_host_directories,
};
use serde_json::{Value, json};
use tokio::time;
use uuid::Uuid;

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
        LocalExecEnv::open(
            &[&self.0],
            None,
            ExecEnvironment::default(),
            CancelToken::new(),
        )
        .await
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn registry() -> ToolRegistry<LocalExecEnv> {
    let mut registry = ToolRegistry::new();
    registry.register(ShellTool);
    registry.register(ReadFileTool);
    registry.register(WriteFileTool);
    registry
}

async fn run(
    registry: &ToolRegistry<LocalExecEnv>,
    env: &LocalExecEnv,
    name: &str,
    args: Value,
) -> Result<ToolOutput, ToolError> {
    let Some(tool) = registry.get(name) else {
        return Err(ToolError::Validation(format!("no tool {name}")));
    };
    tool.execute(args, env, &|_| {}).await
}

async fn assert_outside(env: &LocalExecEnv, path: &Path) {
    let read = env.read_file(path).await;
    assert!(
        matches!(read, Err(ToolError::Validation(_))),
        "read {path:?}: {read:?}"
    );
    let write = env.write_file(path, "x").await;
    assert!(
        matches!(write, Err(ToolError::Validation(_))),
        "write {path:?}: {write:?}"
    );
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

    let status = Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .stdout(Stdio::null())
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("mklink /J exited with {status}")))
    }
}

/// Runs `action` while the content of `dir` cannot be listed but can still be reached.
#[cfg(unix)]
async fn while_unlistable<T>(dir: &Path, action: impl Future<Output = T>) -> io::Result<T> {
    use std::fs::Permissions;
    use std::os::unix::fs::PermissionsExt;

    fs::set_permissions(dir, Permissions::from_mode(0o311))?;
    let output = action.await;
    fs::set_permissions(dir, Permissions::from_mode(0o755))?;
    Ok(output)
}

#[cfg(windows)]
async fn while_unlistable<T>(dir: &Path, action: impl Future<Output = T>) -> io::Result<T> {
    use std::process::{Command, Stdio};

    const EVERYONE: &str = "*S-1-1-0";
    let icacls = |args: [&str; 2]| {
        let status = Command::new("icacls")
            .arg(dir)
            .args(args)
            .stdout(Stdio::null())
            .status()?;
        if status.success() {
            Ok(())
        } else {
            Err(io::Error::other(format!("icacls exited with {status}")))
        }
    };
    icacls(["/deny", &format!("{EVERYONE}:(RD)")])?;
    let output = action.await;
    icacls(["/remove:d", EVERYONE])?;
    Ok(output)
}

#[tokio::test]
async fn paths_that_leave_the_root_are_rejected() -> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    let env = workspace.env().await?;
    let outside = env::temp_dir().join(format!("outside-{}.txt", Uuid::new_v4()));

    for path in [
        outside.as_path(),
        Path::new("../x.txt"),
        Path::new("a/../../x.txt"),
    ] {
        assert_outside(&env, path).await;
    }
    assert!(!outside.exists(), "nothing is written outside the root");
    Ok(())
}

#[tokio::test]
async fn an_absolute_path_inside_the_root_is_accepted() -> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    let env = workspace.env().await?;

    env.write_file(&workspace.0.join("notes").join("a.txt"), "hello")
        .await?;

    assert_eq!(
        env.read_file(Path::new("notes/a.txt")).await?,
        "hello",
        "read back through a relative path"
    );
    Ok(())
}

#[cfg(windows)]
#[tokio::test]
async fn a_root_spelled_in_another_letter_case_is_the_same_root() -> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    let env = workspace.env().await?;
    let upper = PathBuf::from(env.roots()[0].to_string_lossy().to_uppercase());

    env.write_file(&upper.join("case.txt"), "x").await?;

    assert!(workspace.0.join("case.txt").exists(), "written in the root");
    Ok(())
}

#[tokio::test]
async fn links_that_leave_the_root_are_rejected() -> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    let outside = Workspace::new()?;
    fs::write(outside.0.join("secret.txt"), "secret")?;
    fs::create_dir(outside.0.join("gone"))?;
    link_dir(&outside.0, &workspace.0.join("out"))?;
    link_dir(&outside.0.join("gone"), &workspace.0.join("dangling"))?;
    fs::remove_dir(outside.0.join("gone"))?;
    let env = workspace.env().await?;

    for path in ["out/secret.txt", "out/new.txt", "dangling"] {
        assert_outside(&env, Path::new(path)).await;
    }
    assert!(
        !outside.0.join("new.txt").exists() && !outside.0.join("gone").exists(),
        "nothing is written through a link"
    );
    Ok(())
}

#[tokio::test]
async fn a_write_creates_missing_directories_and_reads_back() -> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    let env = workspace.env().await?;

    env.write_file(Path::new("./notes/./day/a.txt"), "hello")
        .await?;

    assert_eq!(
        fs::read_to_string(workspace.0.join("notes").join("day").join("a.txt"))?,
        "hello",
        "file under the root"
    );
    assert_eq!(
        env.read_file(Path::new("notes/day/a.txt")).await?,
        "hello",
        "read back"
    );
    Ok(())
}

#[tokio::test]
async fn file_system_failures_are_execution_errors() -> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    let env = workspace.env().await?;
    env.write_file(Path::new("file.txt"), "x").await?;
    fs::create_dir(workspace.0.join("dir"))?;

    let missing = env.read_file(Path::new("missing.txt")).await;
    let below_file = env.write_file(Path::new("file.txt/inner.txt"), "x").await;
    let onto_dir = env.write_file(Path::new("dir"), "x").await;

    assert!(
        matches!(missing, Err(ToolError::Execution(_))),
        "{missing:?}"
    );
    assert!(
        matches!(below_file, Err(ToolError::Execution(_))),
        "{below_file:?}"
    );
    assert!(
        matches!(onto_dir, Err(ToolError::Execution(_))),
        "{onto_dir:?}"
    );
    Ok(())
}

#[tokio::test]
async fn an_environment_over_a_missing_root_fails_to_open() {
    let missing = env::temp_dir().join(format!("missing-{}", Uuid::new_v4()));

    let opened = LocalExecEnv::open(
        &[&missing],
        None,
        ExecEnvironment::default(),
        CancelToken::new(),
    )
    .await;

    assert!(opened.is_err(), "{opened:?}");
}

#[tokio::test]
async fn an_environment_without_a_root_fails_to_open() {
    let roots: [&Path; 0] = [];

    let opened =
        LocalExecEnv::open(&roots, None, ExecEnvironment::default(), CancelToken::new()).await;

    assert!(
        matches!(&opened, Err(error) if error.kind() == io::ErrorKind::InvalidInput),
        "{opened:?}"
    );
}

#[tokio::test]
async fn several_roots_are_equal_and_need_absolute_paths() -> Result<(), Box<dyn Error>> {
    let parent = Workspace::new()?;
    let (first, second) = (parent.0.join("a"), parent.0.join("b"));
    fs::create_dir(&first)?;
    fs::create_dir(&second)?;
    let env = LocalExecEnv::open(
        &[&second, &first, &second.join(".")],
        None,
        ExecEnvironment::default(),
        CancelToken::new(),
    )
    .await?;
    let canonical = dunce::canonicalize(&parent.0)?;
    assert_eq!(
        env.roots(),
        [canonical.join("a"), canonical.join("b")],
        "canonical, sorted, deduplicated"
    );

    for root in [&first, &second] {
        env.write_file(&root.join("note.txt"), "x").await?;
        assert_eq!(env.read_file(&root.join("note.txt")).await?, "x");
    }
    assert_outside(&env, &parent.0.join("c.txt")).await;
    assert_outside(&env, &first.join("..").join("b").join("note.txt")).await;

    let relative = env.read_file(Path::new("note.txt")).await;
    let Err(ToolError::Validation(message)) = relative else {
        return Err(format!("a relative path was accepted: {relative:?}").into());
    };
    for root in env.roots() {
        assert!(message.contains(&root.display().to_string()), "{message}");
    }
    assert_outside(&env, Path::new("new.txt")).await;
    Ok(())
}

#[tokio::test]
async fn the_data_directory_below_a_bound_ancestor_is_forbidden() -> Result<(), Box<dyn Error>> {
    let home = Workspace::new()?;
    let data = home.0.join("data");
    let scratch = data.join("scratch").join("session");
    fs::create_dir_all(&scratch)?;
    fs::create_dir(home.0.join("data-sibling"))?;
    fs::write(data.join("providers.json"), "secret")?;
    link_dir(&data, &home.0.join("link"))?;
    let env = LocalExecEnv::open(
        &[&home.0],
        Some(&data),
        ExecEnvironment::default(),
        CancelToken::new(),
    )
    .await?;

    for path in [
        "data",
        "data/providers.json",
        "data/new/file.txt",
        "data/scratch/session/a.txt",
        "link/providers.json",
        "link/new.txt",
    ] {
        let read = env.read_file(Path::new(path)).await;
        let write = env.write_file(Path::new(path), "x").await;
        let command = env
            .exec_command(
                "echo x",
                Some(Path::new(path)),
                Duration::from_secs(30),
                &|_| {},
            )
            .await;
        for error in [read.err(), write.err(), command.err()] {
            assert!(
                matches!(&error, Some(ToolError::Validation(message)) if message.starts_with("path inside engine data directory is forbidden: ")),
                "{path}: {error:?}"
            );
        }
    }
    assert_eq!(fs::read_to_string(data.join("providers.json"))?, "secret");
    assert!(!data.join("new").exists() && !data.join("new.txt").exists());

    env.write_file(Path::new("data-sibling/a.txt"), "x").await?;
    env.write_file(Path::new("a.txt"), "x").await?;
    Ok(())
}

#[tokio::test]
async fn a_root_inside_the_data_directory_gives_access_to_itself_only() -> Result<(), Box<dyn Error>>
{
    let data = Workspace::new()?;
    let scratch = data.0.join("scratch").join("session");
    fs::create_dir_all(&scratch)?;
    fs::write(data.0.join("providers.json"), "secret")?;
    let env = LocalExecEnv::open(
        &[&scratch],
        Some(&data.0),
        ExecEnvironment::default(),
        CancelToken::new(),
    )
    .await?;

    env.write_file(Path::new("a.txt"), "x").await?;

    assert_eq!(env.read_file(&scratch.join("a.txt")).await?, "x");
    assert_outside(&env, &data.0.join("providers.json")).await;
    Ok(())
}

#[tokio::test]
async fn a_forbidden_directory_missing_at_open_is_still_forbidden() -> Result<(), Box<dyn Error>> {
    let home = Workspace::new()?;
    let data = dunce::canonicalize(&home.0)?.join("data");
    let env = LocalExecEnv::open(
        &[&home.0],
        Some(&data),
        ExecEnvironment::default(),
        CancelToken::new(),
    )
    .await?;

    assert_outside(&env, Path::new("data/new.txt")).await;

    assert!(!data.exists(), "nothing is created");
    Ok(())
}

#[tokio::test]
async fn a_command_starts_in_its_workdir() -> Result<(), Box<dyn Error>> {
    let parent = Workspace::new()?;
    let (first, second) = (parent.0.join("a"), parent.0.join("b"));
    fs::create_dir_all(first.join("nested"))?;
    fs::create_dir(&second)?;
    fs::write(first.join("nested").join("marker.txt"), "nested")?;
    fs::write(second.join("marker.txt"), "second")?;
    let print = if cfg!(windows) {
        "type marker.txt"
    } else {
        "cat marker.txt"
    };
    let registry = registry();
    let single = LocalExecEnv::open(
        &[&first],
        None,
        ExecEnvironment::default(),
        CancelToken::new(),
    )
    .await?;
    let several = LocalExecEnv::open(
        &[&first, &second],
        None,
        ExecEnvironment::default(),
        CancelToken::new(),
    )
    .await?;

    for (env, workdir, expected) in [
        (&single, PathBuf::from("nested"), "nested"),
        (&single, first.join("nested"), "nested"),
        (&several, first.join("nested"), "nested"),
        (&several, second.clone(), "second"),
    ] {
        let ran = run(
            &registry,
            env,
            "shell",
            json!({ "command": print, "workdir": workdir }),
        )
        .await?;
        let details = ran.details.ok_or("missing shell details")?;
        assert_eq!(details["stdout"], expected, "{workdir:?}: {details}");
    }

    let marker = second.join("marker.txt");
    for (env, workdir) in [
        (&several, None),
        (&several, Some(PathBuf::from("nested"))),
        (&several, Some(parent.0.clone())),
        (&several, Some(marker)),
        (&single, Some(PathBuf::from("missing"))),
        (&single, Some(second.clone())),
        (&single, Some(PathBuf::from("../b"))),
    ] {
        let refused = run(
            &registry,
            env,
            "shell",
            json!({ "command": print, "workdir": workdir }),
        )
        .await;
        assert!(
            matches!(refused, Err(ToolError::Validation(_))),
            "{workdir:?}: {refused:?}"
        );
    }

    let omitted = run(&registry, &several, "shell", json!({ "command": print })).await;
    let Err(ToolError::Validation(message)) = omitted else {
        return Err(format!("an omitted workdir was accepted: {omitted:?}").into());
    };
    assert!(message.contains("workdir"), "{message}");
    for root in several.roots() {
        assert!(message.contains(&root.display().to_string()), "{message}");
    }
    Ok(())
}

#[tokio::test]
async fn a_command_reports_its_exit_code_and_streams_incremental_output()
-> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    let env = workspace.env().await?;
    let chunks = Mutex::new(Vec::new());

    let result = env
        .exec_command(
            "echo out&& echo err 1>&2&& exit 3",
            None,
            Duration::from_secs(30),
            &|chunk| {
                chunks
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(chunk.to_owned());
            },
        )
        .await?;

    assert_eq!(result.exit_code, Some(3), "exit code");
    assert_eq!(result.stdout.trim(), "out", "stdout");
    assert_eq!(result.stderr.trim(), "err", "stderr");
    assert_eq!(result.stop, None, "ran to its end");
    let streamed = chunks
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .concat();
    assert!(
        streamed.contains("out") && streamed.contains("err"),
        "live output streamed: {streamed:?}"
    );
    Ok(())
}

#[tokio::test]
async fn a_command_runs_in_the_root() -> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    let env = workspace.env().await?;
    env.write_file(Path::new("marker.txt"), "here").await?;
    let print = if cfg!(windows) {
        "type marker.txt"
    } else {
        "cat marker.txt"
    };

    let result = env
        .exec_command(print, None, Duration::from_secs(30), &|_| {})
        .await?;

    assert_eq!(
        (result.exit_code, result.stdout.as_str()),
        (Some(0), "here"),
        "{result:?}"
    );
    Ok(())
}

#[tokio::test]
async fn a_command_past_its_timeout_is_stopped_with_its_output_so_far() -> Result<(), Box<dyn Error>>
{
    let workspace = Workspace::new()?;
    let env = workspace.env().await?;
    let started = Instant::now();

    let ran = run(
        &registry(),
        &env,
        "shell",
        json!({ "command": STARTED_THEN_WAITS, "timeout": 1 }),
    )
    .await?;

    assert!(
        started.elapsed() < Duration::from_secs(30),
        "process tree stopped"
    );
    assert!(
        ran.content.contains("stopped: timed out after 1 s"),
        "model content reports timeout: {}",
        ran.content
    );
    let details = ran.details.ok_or("missing shell details")?;
    assert_eq!(details["stopped"], "timed out after 1 s", "{details}");
    assert_eq!(
        details["stdout"].as_str().map(str::trim),
        Some("started"),
        "{details}"
    );
    Ok(())
}

#[tokio::test]
async fn cancelling_the_turn_stops_a_running_command() -> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    let cancel = CancelToken::new();
    let env = LocalExecEnv::open(
        &[&workspace.0],
        None,
        ExecEnvironment::default(),
        cancel.clone(),
    )
    .await?;
    tokio::spawn(async move {
        time::sleep(Duration::from_millis(500)).await;
        cancel.cancel();
    });

    let result = env
        .exec_command(STARTED_THEN_WAITS, None, Duration::from_secs(60), &|_| {})
        .await?;

    assert_eq!(result.stop, Some(CommandStop::Aborted), "{result:?}");
    assert_eq!(result.stdout.trim(), "started", "output so far");
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn a_command_that_ignores_sigterm_is_killed() -> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    let env = workspace.env().await?;
    let started = Instant::now();

    let result = env
        .exec_command(
            "trap '' TERM; sleep 60",
            None,
            Duration::from_secs(1),
            &|_| {},
        )
        .await?;

    assert_eq!(
        result.stop,
        Some(CommandStop::TimedOut(Duration::from_secs(1))),
        "{result:?}"
    );
    assert!(
        started.elapsed() < Duration::from_secs(30),
        "killed after the grace period"
    );
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn cancelling_for_shutdown_kills_a_command_without_the_sigterm_grace_period()
-> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    let cancel = CancelToken::new();
    let env = LocalExecEnv::open(
        &[&workspace.0],
        None,
        ExecEnvironment::default(),
        cancel.clone(),
    )
    .await?;
    tokio::spawn(async move {
        time::sleep(Duration::from_millis(500)).await;
        cancel.cancel_immediate();
    });
    let started = Instant::now();

    let result = env
        .exec_command(
            "trap '' TERM; sleep 60",
            None,
            Duration::from_secs(60),
            &|_| {},
        )
        .await?;

    let elapsed = started.elapsed();
    assert_eq!(result.stop, Some(CommandStop::Aborted), "{result:?}");
    assert!(
        elapsed < Duration::from_secs(2),
        "expected a kill before the 2s grace period, took {elapsed:?}"
    );
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn stopping_a_command_also_kills_grandchildren_that_ignore_sigterm()
-> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    let env = workspace.env().await?;

    let result = env
        .exec_command(
            "sh -c 'trap \"\" TERM; echo $$ > grandchild.pid; exec sleep 60' & wait",
            None,
            Duration::from_secs(1),
            &|_| {},
        )
        .await?;

    assert_eq!(
        result.stop,
        Some(CommandStop::TimedOut(Duration::from_secs(1))),
        "{result:?}"
    );
    wait_until_gone(&fs::read_to_string(workspace.0.join("grandchild.pid"))?).await
}

#[cfg(unix)]
#[tokio::test]
async fn a_command_that_closes_its_output_still_stops_at_its_timeout() -> Result<(), Box<dyn Error>>
{
    let workspace = Workspace::new()?;
    let env = workspace.env().await?;

    let result = env
        .exec_command(
            "exec >/dev/null 2>&1; sleep 30",
            None,
            Duration::from_secs(1),
            &|_| {},
        )
        .await?;

    assert_eq!(
        result.stop,
        Some(CommandStop::TimedOut(Duration::from_secs(1))),
        "{result:?}"
    );
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn cancelling_a_command_that_closed_its_output_stops_it() -> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    let cancel = CancelToken::new();
    let env = LocalExecEnv::open(
        &[&workspace.0],
        None,
        ExecEnvironment::default(),
        cancel.clone(),
    )
    .await?;
    tokio::spawn(async move {
        time::sleep(Duration::from_millis(500)).await;
        cancel.cancel();
    });

    let result = env
        .exec_command(
            "exec >/dev/null 2>&1; sleep 30",
            None,
            Duration::from_secs(60),
            &|_| {},
        )
        .await?;

    assert_eq!(result.stop, Some(CommandStop::Aborted), "{result:?}");
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn a_finished_command_leaves_no_background_process_running() -> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    let env = workspace.env().await?;

    let result = env
        .exec_command(
            "sleep 60 >/dev/null 2>&1 & echo $! > background.pid",
            None,
            Duration::from_secs(30),
            &|_| {},
        )
        .await?;

    assert_eq!(result.stop, None, "{result:?}");
    wait_until_gone(&fs::read_to_string(workspace.0.join("background.pid"))?).await
}

#[cfg(windows)]
#[tokio::test]
async fn a_finished_command_leaves_no_background_process_running() -> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    fs::write(
        workspace.0.join("late.cmd"),
        "@ping -n 2 127.0.0.1 >nul\r\n@echo alive> alive.txt\r\n",
    )?;
    let env = workspace.env().await?;

    let result = env
        .exec_command(
            "start /B cmd /C late.cmd",
            None,
            Duration::from_secs(30),
            &|_| {},
        )
        .await?;

    assert_eq!(result.stop, None, "{result:?}");
    time::sleep(Duration::from_secs(3)).await;
    assert!(
        !workspace.0.join("alive.txt").exists(),
        "the background process outlived its command"
    );
    Ok(())
}

#[cfg(unix)]
async fn wait_until_gone(pid: &str) -> Result<(), Box<dyn Error>> {
    use std::process::Command;

    let pid = pid.trim();
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let output = Command::new("ps")
            .args(["-o", "stat=", "-p", pid])
            .output()?;
        let stat = String::from_utf8_lossy(&output.stdout);
        let stat = stat.trim();
        if stat.is_empty() || stat.starts_with('Z') {
            return Ok(());
        }
        assert!(
            Instant::now() < deadline,
            "process {pid} still running: {stat}"
        );
        time::sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test]
async fn a_timeout_outside_its_range_fails_validation() -> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    let env = workspace.env().await?;

    for timeout in [0, 3601] {
        let result = run(
            &registry(),
            &env,
            "shell",
            json!({ "command": "echo x", "timeout": timeout }),
        )
        .await;
        assert!(
            matches!(result, Err(ToolError::Validation(_))),
            "{timeout}: {result:?}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn the_registry_offers_each_builtin_tool_under_its_spec_name() -> Result<(), Box<dyn Error>> {
    let registry = registry();

    let names: BTreeSet<String> = registry.specs().into_iter().map(|spec| spec.name).collect();

    assert_eq!(
        names,
        BTreeSet::from([
            "shell".to_owned(),
            "read_file".to_owned(),
            "write_file".to_owned()
        ]),
        "registered tool names"
    );
    for spec in registry.specs() {
        assert_eq!(
            spec.parameters["type"], "object",
            "{} parameters",
            spec.name
        );
        assert!(
            registry.get(&spec.name).is_some(),
            "{} is found under its spec name",
            spec.name
        );
    }
    assert!(registry.get("missing").is_none(), "unknown tool");
    Ok(())
}

#[tokio::test]
async fn the_tools_write_read_and_run_in_the_root() -> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    let env = workspace.env().await?;
    let registry = registry();

    let written = run(
        &registry,
        &env,
        "write_file",
        json!({ "path": "a.txt", "content": "text" }),
    )
    .await?;
    let read = run(&registry, &env, "read_file", json!({ "path": "a.txt" })).await?;
    let ran = run(
        &registry,
        &env,
        "shell",
        json!({ "command": "echo ran&& echo warn 1>&2" }),
    )
    .await?;

    assert_eq!(
        written,
        ToolOutput {
            content: "wrote 4 bytes to a.txt".to_owned(),
            details: Some(json!({ "path": "a.txt", "bytes": 4 })),
        },
        "write result"
    );
    assert_eq!(
        read,
        ToolOutput {
            content: "text".to_owned(),
            details: Some(json!({ "path": "a.txt" })),
        },
        "read result"
    );
    assert!(
        ran.content.contains("ran")
            && ran.content.contains("stderr:\nwarn")
            && ran.content.contains("exit_code: 0"),
        "shell plain-text content: {}",
        ran.content
    );
    let ran_details = ran.details.ok_or("missing shell details")?;
    assert_eq!(
        ran_details,
        json!({
            "exit_code": 0,
            "stdout": ran_details["stdout"],
            "stderr": ran_details["stderr"],
        }),
        "shell details without a stop"
    );
    assert_eq!(
        ran_details["stdout"].as_str().map(str::trim),
        Some("ran"),
        "shell stdout"
    );
    Ok(())
}

#[tokio::test]
async fn arguments_that_miss_a_parameter_fail_validation() -> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    let env = workspace.env().await?;
    let registry = registry();

    for (name, args) in [
        ("shell", json!({})),
        ("read_file", json!({ "file": "a.txt" })),
        ("write_file", json!({ "path": "a.txt" })),
    ] {
        let result = run(&registry, &env, name, args).await;
        let Err(error) = result else {
            return Err(format!("{name} accepted invalid arguments").into());
        };
        assert!(
            error.to_string().starts_with("validation error: "),
            "{name}: {error}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn an_execution_error_tells_the_model_what_failed() -> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    let env = workspace.env().await?;
    fs::create_dir(workspace.0.join("dir"))?;
    let removed = Workspace::new()?;
    let without_root = removed.env().await?;
    fs::remove_dir_all(&removed.0)?;
    let registry = registry();

    let cases = [
        (
            run(
                &registry,
                &env,
                "read_file",
                json!({ "path": "missing.txt" }),
            )
            .await,
            "execution error: read missing.txt: ",
        ),
        (
            run(
                &registry,
                &env,
                "write_file",
                json!({ "path": "dir", "content": "x" }),
            )
            .await,
            "execution error: write dir: ",
        ),
        (
            run(
                &registry,
                &without_root,
                "shell",
                json!({ "command": "echo out" }),
            )
            .await,
            "execution error: spawn command: ",
        ),
    ];

    for (result, prefix) in cases {
        let Err(error) = result else {
            return Err(format!("expected {prefix}, got {result:?}").into());
        };
        assert!(error.to_string().starts_with(prefix), "{error}");
    }
    Ok(())
}

struct AbortedEmptyEnv;

impl ExecEnv for AbortedEmptyEnv {
    async fn read_file(&self, _path: &Path) -> Result<String, ToolError> {
        Err(ToolError::Execution("unused".to_string()))
    }

    async fn write_file(&self, _path: &Path, _content: &str) -> Result<(), ToolError> {
        Err(ToolError::Execution("unused".to_string()))
    }

    async fn exec_command(
        &self,
        _command: &str,
        _workdir: Option<&Path>,
        _timeout: Duration,
        _on_output: &(dyn Fn(&str) + Send + Sync),
    ) -> Result<ExecCommandResult, ToolError> {
        Ok(ExecCommandResult {
            exit_code: None,
            stdout: String::new(),
            stderr: String::new(),
            stop: Some(CommandStop::Aborted),
        })
    }
}

#[tokio::test]
async fn signal_termination_without_output_or_exit_code_formats_stop_reason()
-> Result<(), Box<dyn Error>> {
    use lemma_exec::tool::Tool;

    let out = ShellTool
        .execute(json!({ "command": "noop" }), &AbortedEmptyEnv, &|_| {})
        .await?;
    assert_eq!(
        out.content, "stopped: aborted",
        "empty streams and signal stop"
    );
    assert_eq!(
        out.details,
        Some(json!({
            "exit_code": null,
            "stdout": "",
            "stderr": "",
            "stopped": "aborted",
        })),
        "signal stop details"
    );
    Ok(())
}

#[tokio::test]
async fn read_file_rejects_files_larger_than_two_megabytes() -> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    let env = workspace.env().await?;
    let huge_path = workspace.0.join("huge.bin");
    fs::write(&huge_path, vec![b'x'; 2 * 1024 * 1024 + 1])?;

    let err = run(
        &registry(),
        &env,
        "read_file",
        json!({ "path": "huge.bin" }),
    )
    .await;
    assert!(
        matches!(&err, Err(ToolError::Validation(msg)) if msg.contains("2 MB")),
        "expected 2 MB validation error, got {err:?}"
    );
    Ok(())
}

#[tokio::test]
async fn command_spawning_background_grandchild_inheriting_stdout_finishes_within_drain_grace()
-> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    let env = workspace.env().await?;
    let cmd = if cfg!(windows) {
        "start /B ping -n 60 127.0.0.1 & echo parent_done"
    } else {
        "sleep 60 >/dev/stdout 2>&1 & echo parent_done"
    };
    let started = Instant::now();

    let res = env
        .exec_command(cmd, None, Duration::from_secs(30), &|_| {})
        .await?;

    assert!(
        started.elapsed() < Duration::from_secs(10),
        "returned promptly after 200ms pipe drain instead of hanging 30s: {:?}",
        started.elapsed()
    );
    assert_eq!(res.stop, None, "main shell exited cleanly");
    assert!(
        res.stdout.contains("parent_done"),
        "captured parent output: {:?}",
        res.stdout
    );

    fs::write(workspace.0.join("invalid.bin"), [0xff_u8, 0xfe])?;
    let invalid = run(
        &registry(),
        &env,
        "read_file",
        json!({ "path": "invalid.bin" }),
    )
    .await;
    assert!(
        matches!(invalid, Err(ToolError::Execution(msg)) if msg.starts_with("read invalid.bin:")),
        "non-utf8 file read fails as execution error"
    );
    Ok(())
}

#[tokio::test]
async fn listing_a_host_directory_returns_the_directories_in_it() -> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    let canonical = dunce::canonicalize(&workspace.0)?;
    let data = workspace.0.join("data");
    for name in ["beta", "Alpha", "data", "gone"] {
        fs::create_dir(workspace.0.join(name))?;
    }
    fs::write(workspace.0.join("file.txt"), "x")?;
    link_dir(&workspace.0.join("beta"), &workspace.0.join("Link"))?;
    link_dir(&data, &workspace.0.join("data-link"))?;
    link_dir(&workspace.0.join("gone"), &workspace.0.join("dangling"))?;
    fs::remove_dir(workspace.0.join("gone"))?;

    let list = list_host_directories(Some(&workspace.0.join(".")), Some(&data)).await?;

    assert_eq!(list.current.as_deref(), canonical.to_str());
    assert_eq!(
        list.parent.as_deref(),
        canonical.parent().and_then(Path::to_str)
    );
    let entries: Vec<(&str, &Path)> = list
        .entries
        .iter()
        .map(|entry| (entry.name.as_str(), Path::new(&entry.path)))
        .collect();
    assert_eq!(
        entries,
        [
            ("Alpha", canonical.join("Alpha").as_path()),
            ("beta", canonical.join("beta").as_path()),
            ("Link", canonical.join("Link").as_path()),
        ]
    );

    let unfiltered = list_host_directories(Some(&workspace.0), None).await?;
    assert_eq!(unfiltered.entries.len(), 5, "{unfiltered:?}");
    Ok(())
}

#[tokio::test]
async fn an_unreadable_directory_is_not_offered_as_the_parent() -> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    let locked = workspace.0.join("locked");
    let open = locked.join("open");
    fs::create_dir_all(open.join("inner"))?;
    let canonical = dunce::canonicalize(&open)?;

    let (above, list) = while_unlistable(&locked, async {
        (
            list_host_directories(Some(&locked), None).await,
            list_host_directories(Some(&open), None).await,
        )
    })
    .await?;

    assert!(matches!(above, Err(HostDirectoryError::Io(_))), "{above:?}");
    let list = list?;
    assert_eq!(list.current.as_deref(), canonical.to_str());
    assert_eq!(list.parent, None);
    let names: Vec<&str> = list.entries.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["inner"]);
    Ok(())
}

#[tokio::test]
async fn listing_a_missing_path_or_a_file_fails() -> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    let file = workspace.0.join("file.txt");
    fs::write(&file, "x")?;

    for path in [&file, &workspace.0.join("missing")] {
        let listed = list_host_directories(Some(path), None).await;
        assert!(
            matches!(listed, Err(HostDirectoryError::Io(_))),
            "{path:?}: {listed:?}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn listing_the_forbidden_directory_or_anything_inside_it_fails() -> Result<(), Box<dyn Error>>
{
    let workspace = Workspace::new()?;
    let data = workspace.0.join("data");
    fs::create_dir_all(data.join("sessions"))?;
    fs::create_dir(workspace.0.join("data-backup"))?;
    let link = workspace.0.join("link");
    link_dir(&data, &link)?;

    for path in [
        &data,
        &data.join("sessions"),
        &link,
        &link.join("sessions"),
        &workspace.0.join("data-backup").join("..").join("data"),
    ] {
        let listed = list_host_directories(Some(path), Some(&data)).await;
        assert!(
            matches!(listed, Err(HostDirectoryError::Forbidden)),
            "{path:?}: {listed:?}"
        );
    }
    let sibling = workspace.0.join("data-backup");
    let listed = list_host_directories(Some(&sibling), Some(&data)).await;
    assert!(listed.is_ok(), "only the name starts alike: {listed:?}");
    Ok(())
}

#[tokio::test]
async fn listing_starts_at_the_drives_or_the_home_directory() -> Result<(), Box<dyn Error>> {
    let temp = dunce::canonicalize(env::temp_dir())?;
    let root = temp.ancestors().last().ok_or("no root")?;

    let start = list_host_directories(None, None).await?;
    let at_root = list_host_directories(Some(root), None).await?;

    assert_eq!(at_root.current.as_deref(), root.to_str());
    assert_eq!(at_root.parent, None, "nothing above a root");
    if cfg!(windows) {
        let home = env::home_dir().ok_or("no home directory")?;
        assert_eq!((start.current, start.parent), (None, None));
        let paths: Vec<&Path> = start.entries.iter().map(|e| Path::new(&e.path)).collect();
        assert_eq!(paths.first(), Some(&home.as_path()), "{paths:?}");
        assert!(paths.contains(&root), "{paths:?}");
    } else {
        assert!(start.current.is_some(), "{start:?}");
    }
    Ok(())
}
