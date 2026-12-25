//! The built-in tools over `LocalExecEnv` against a real temporary workspace.

use std::collections::BTreeSet;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use std::{env, fs, io};

use lemma_tool::{
    ReadFileTool, ShellTool, Tool, ToolError, ToolOutput, ToolRegistry, WriteFileTool,
};
use lemma_workspace::{
    CancelToken, CommandStop, ExecCommandResult, ExecEnv, ExecEnvironment, ExecError, LocalExecEnv,
};
use serde_json::{Value, json};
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
    async fn read_file(&self, _path: &Path) -> Result<String, ExecError> {
        Err(ExecError::Execution("unused".to_string()))
    }

    async fn write_file(&self, _path: &Path, _content: &str) -> Result<(), ExecError> {
        Err(ExecError::Execution("unused".to_string()))
    }

    async fn exec_command(
        &self,
        _command: &str,
        _workdir: Option<&Path>,
        _timeout: Duration,
        _on_output: &(dyn Fn(&str) + Send + Sync),
    ) -> Result<ExecCommandResult, ExecError> {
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
