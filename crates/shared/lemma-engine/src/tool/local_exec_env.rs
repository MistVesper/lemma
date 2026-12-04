use std::fmt::{self, Display};
use std::io;
use std::path::{Component, Path, PathBuf};
use std::pin::{Pin, pin};
use std::process::{ExitStatus, Stdio};
use std::time::Duration;

use tokio::{fs, process, time};

use crate::tool::output_capture::OutputCapture;
use crate::tool::{CancelToken, ToolError};

#[cfg(not(windows))]
const STOP_GRACE: Duration = Duration::from_secs(2);

type Finished = (OutputCapture, OutputCapture, io::Result<ExitStatus>);

/// Why a command stopped before it finished.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandStop {
    TimedOut(Duration),
    Aborted,
}

impl Display for CommandStop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TimedOut(timeout) => write!(f, "timed out after {} s", timeout.as_secs()),
            Self::Aborted => f.write_str("aborted"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ExecCommandResult {
    /// `None` when a signal ended the command.
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub stop: Option<CommandStop>,
}

/// The session directory the tools of one turn work in; cancelling the token stops a running
/// command.
#[derive(Debug)]
pub struct LocalExecEnv {
    root: PathBuf,
    cancel: CancelToken,
}

impl LocalExecEnv {
    #[cfg(windows)]
    pub const SHELL: &str = "cmd";
    #[cfg(not(windows))]
    pub const SHELL: &str = "sh";

    pub async fn open(root: &Path, cancel: CancelToken) -> io::Result<Self> {
        Ok(Self { root: canonical(root).await?, cancel })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub async fn read_file(&self, path: &Path) -> Result<String, ToolError> {
        let resolved = self.resolve(path).await?;
        fs::read_to_string(&resolved).await.map_err(|e| ToolError::Execution(format!("read {}: {e}", path.display())))
    }

    /// Creates missing parent directories.
    pub async fn write_file(&self, path: &Path, content: &str) -> Result<(), ToolError> {
        let resolved = self.resolve(path).await?;
        let parent = resolved.parent().unwrap_or(&self.root);
        let failed = |action: &str, e: io::Error| ToolError::Execution(format!("{action} {}: {e}", path.display()));
        fs::create_dir_all(parent).await.map_err(|e| failed("create dirs for", e))?;
        fs::write(&resolved, content).await.map_err(|e| failed("write", e))
    }

    /// Runs `command` in the root until it exits, `timeout` passes, or the turn is cancelled.
    pub async fn exec_command(&self, command: &str, timeout: Duration) -> Result<ExecCommandResult, ToolError> {
        let mut child = shell(command)
            .current_dir(&self.root)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| ToolError::Execution(format!("spawn command: {e}")))?;
        let pid = child.id().ok_or(ToolError::Execution("spawn command: no process id".to_owned()))?;
        let (stdout, stderr) = (child.stdout.take(), child.stderr.take());
        let mut run =
            pin!(async { tokio::join!(OutputCapture::read(stdout), OutputCapture::read(stderr), child.wait()) });
        let stop = tokio::select! {
            finished = &mut run => return Ok(command_result(finished, None)),
            () = time::sleep(timeout) => CommandStop::TimedOut(timeout),
            () = self.cancel.cancelled() => CommandStop::Aborted,
        };
        let finished = stop_tree(pid, run).await;
        Ok(command_result(finished, Some(stop)))
    }

    /// Rejects `..` before joining, then canonicalizes the nearest existing ancestor (a dangling link
    /// fails there) and requires the result to stay inside the root.
    async fn resolve(&self, path: &Path) -> Result<PathBuf, ToolError> {
        let outside = || ToolError::Validation(format!("path outside the session directory: {}", path.display()));
        if path.components().any(|part| part == Component::ParentDir) {
            return Err(outside());
        }
        let target = self.root.join(path);
        let mut existing = target.as_path();
        while fs::symlink_metadata(existing).await.is_err()
            && let Some(parent) = existing.parent()
        {
            existing = parent;
        }
        let resolve_failed = |e| ToolError::Validation(format!("resolve {}: {e}", path.display()));
        let mut resolved = canonical(existing).await.map_err(resolve_failed)?;
        resolved.extend(target.strip_prefix(existing).unwrap_or(Path::new("")));
        if resolved.starts_with(&self.root) { Ok(resolved) } else { Err(outside()) }
    }
}

/// Strips the `\\?\` prefix Windows canonicalization adds, which `cmd` rejects as a directory.
async fn canonical(path: &Path) -> io::Result<PathBuf> {
    let canonical = fs::canonicalize(path).await?;
    Ok(dunce::simplified(&canonical).to_path_buf())
}

fn command_result((stdout, stderr, status): Finished, stop: Option<CommandStop>) -> ExecCommandResult {
    ExecCommandResult {
        exit_code: status.ok().and_then(|status| status.code()),
        stdout: stdout.into_text(),
        stderr: stderr.into_text(),
        stop,
    }
}

#[cfg(windows)]
fn shell(command: &str) -> process::Command {
    let mut cmd = process::Command::new(LocalExecEnv::SHELL);
    cmd.arg("/C").arg(command);
    cmd
}

#[cfg(not(windows))]
fn shell(command: &str) -> process::Command {
    let mut cmd = process::Command::new(LocalExecEnv::SHELL);
    cmd.arg("-c").arg(command).process_group(0);
    cmd
}

#[cfg(windows)]
async fn stop_tree(pid: u32, run: Pin<&mut impl Future<Output = Finished>>) -> Finished {
    let _ = process::Command::new("taskkill").args(["/T", "/F", "/PID", &pid.to_string()]).output().await;
    run.await
}

#[cfg(not(windows))]
async fn stop_tree(pid: u32, mut run: Pin<&mut impl Future<Output = Finished>>) -> Finished {
    signal_group(pid, libc::SIGTERM);
    if let Ok(finished) = time::timeout(STOP_GRACE, run.as_mut()).await {
        return finished;
    }
    signal_group(pid, libc::SIGKILL);
    run.await
}

#[cfg(not(windows))]
fn signal_group(pid: u32, signal: libc::c_int) {
    // SAFETY: `kill` takes no pointers; the negated id names the process
    // group the command leads, created by `process_group(0)`.
    unsafe { libc::kill(-pid.cast_signed(), signal) };
}
