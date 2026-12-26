//! `LocalExecEnv` against real temporary directories.

mod common;

use std::error::Error;
use std::path::Path;
#[cfg(windows)]
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;
#[cfg(unix)]
use std::time::Instant;
use std::{env, fs, io};

use lemma_workspace::{
    CancelToken, CommandStop, ExecEnv, ExecEnvironment, ExecError, LocalExecEnv,
};
use tokio::time;
use uuid::Uuid;

use crate::common::{Workspace, link_dir};

/// Prints `started`, then waits far longer than any test timeout.
#[cfg(windows)]
const STARTED_THEN_WAITS: &str = "echo started&& ping -n 60 127.0.0.1 >nul";
#[cfg(not(windows))]
const STARTED_THEN_WAITS: &str = "echo started; sleep 60";

async fn assert_outside(env: &LocalExecEnv, path: &Path) {
    let read = env.read_file(path).await;
    assert!(
        matches!(read, Err(ExecError::Validation(_))),
        "read {path:?}: {read:?}"
    );
    let write = env.write_file(path, "x").await;
    assert!(
        matches!(write, Err(ExecError::Validation(_))),
        "write {path:?}: {write:?}"
    );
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
        matches!(missing, Err(ExecError::Execution(_))),
        "{missing:?}"
    );
    assert!(
        matches!(below_file, Err(ExecError::Execution(_))),
        "{below_file:?}"
    );
    assert!(
        matches!(onto_dir, Err(ExecError::Execution(_))),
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
    let Err(ExecError::Validation(message)) = relative else {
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
                matches!(&error, Some(ExecError::Validation(message)) if message.starts_with("path inside engine data directory is forbidden: ")),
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
