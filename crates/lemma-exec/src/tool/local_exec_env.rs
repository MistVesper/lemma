use std::io;
use std::path::{Component, Path, PathBuf};
use std::pin::pin;
use std::process::Stdio;
use std::time::Duration;

use tokio::{fs, time};

use crate::tool::cancel_token::CancelToken;
use crate::tool::exec_env::{CommandStop, ExecCommandResult, ExecEnv};
use crate::tool::output_capture::OutputCapture;
use crate::tool::process_tree::{self, ProcessTree};
use crate::tool::tool_error::ToolError;

const MAX_READ_FILE_BYTES: u64 = 2 * 1024 * 1024;
const PIPE_DRAIN_GRACE: Duration = Duration::from_millis(200);

/// Host execution environment confined to a root directory.
///
/// Paths resolve through symlinks and must land under the canonical root;
/// a dangling link is refused. Commands start in the root and are
/// otherwise unconfined; a stopped or exited command's whole process tree ends.
#[derive(Debug)]
pub struct LocalExecEnv {
    root: PathBuf,
    cancel: CancelToken,
}

impl LocalExecEnv {
    /// The shell commands run in.
    pub const SHELL: &str = process_tree::SHELL;

    /// Opens an environment confined to the canonical form of `root`, whose
    /// running command stops when `cancel` fires.
    ///
    /// # Errors
    ///
    /// The [`io::Error`] when `root` cannot be resolved, for example
    /// because it does not exist.
    pub async fn open(root: &Path, cancel: CancelToken) -> io::Result<Self> {
        Ok(Self {
            root: canonical(root).await?,
            cancel,
        })
    }

    /// The canonical root directory.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    async fn resolve(&self, path: &Path) -> Result<PathBuf, ToolError> {
        let outside = || {
            ToolError::Validation(format!(
                "path outside the session directory: {}",
                path.display()
            ))
        };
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
        let mut resolved = canonical(existing)
            .await
            .map_err(|e| ToolError::Validation(format!("resolve {}: {e}", path.display())))?;
        resolved.extend(target.strip_prefix(existing).unwrap_or(Path::new("")));
        if resolved.starts_with(&self.root) {
            Ok(resolved)
        } else {
            Err(outside())
        }
    }
}

impl ExecEnv for LocalExecEnv {
    async fn read_file(&self, path: &Path) -> Result<String, ToolError> {
        let resolved = self.resolve(path).await?;
        let meta = fs::metadata(&resolved)
            .await
            .map_err(|e| ToolError::Execution(format!("read {}: {e}", path.display())))?;
        if meta.len() > MAX_READ_FILE_BYTES {
            return Err(ToolError::Validation(format!(
                "{} is {} bytes, exceeding the 2 MB read_file limit; inspect ranges with bash instead",
                path.display(),
                meta.len()
            )));
        }
        fs::read_to_string(&resolved)
            .await
            .map_err(|e| ToolError::Execution(format!("read {}: {e}", path.display())))
    }

    async fn write_file(&self, path: &Path, content: &str) -> Result<(), ToolError> {
        let resolved = self.resolve(path).await?;
        let parent = resolved.parent().unwrap_or(&self.root);
        fs::create_dir_all(parent).await.map_err(|e| {
            ToolError::Execution(format!("create dirs for {}: {e}", path.display()))
        })?;
        fs::write(&resolved, content)
            .await
            .map_err(|e| ToolError::Execution(format!("write {}: {e}", path.display())))
    }

    async fn exec_command(
        &self,
        command: &str,
        timeout: Duration,
        on_output: &(dyn Fn(&str) + Send + Sync),
    ) -> Result<ExecCommandResult, ToolError> {
        let mut child = process_tree::shell_command(command)
            .current_dir(&self.root)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| ToolError::Execution(format!("spawn command: {e}")))?;
        let pid = child.id().unwrap_or(0);
        let mut tree = ProcessTree::bind(&child, pid);
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let mut stdout_cap = OutputCapture::default();
        let mut stderr_cap = OutputCapture::default();
        let (exit_code, stop) = {
            let mut pipes = pin!(async {
                tokio::join!(
                    stdout_cap.read_into(stdout, on_output),
                    stderr_cap.read_into(stderr, on_output),
                );
            });
            let mut pipes_open = true;
            let mut deadline = pin!(time::sleep(timeout));

            enum Ended {
                Exited(Option<i32>),
                Stopped(CommandStop),
            }

            let ended = loop {
                tokio::select! {
                    () = &mut pipes, if pipes_open => pipes_open = false,
                    status = child.wait() => break Ended::Exited(status.ok().and_then(|s| s.code())),
                    () = &mut deadline => break Ended::Stopped(CommandStop::TimedOut(timeout)),
                    () = self.cancel.cancelled() => break Ended::Stopped(CommandStop::Aborted),
                }
            };

            let (exit_code, stop) = match ended {
                Ended::Exited(code) => (code, None),
                Ended::Stopped(stop) => {
                    let immediate = self.cancel.is_immediate();
                    let mut terminate = pin!(process_tree::terminate_tree(
                        &mut tree, &mut child, immediate
                    ));
                    let code = loop {
                        tokio::select! {
                            () = &mut pipes, if pipes_open => pipes_open = false,
                            code = &mut terminate => break code,
                        }
                    };
                    (code, Some(stop))
                }
            };
            if pipes_open {
                let _ = time::timeout(PIPE_DRAIN_GRACE, &mut pipes).await;
            }
            if stop.is_none() {
                tree.kill_immediate().await;
            }
            (exit_code, stop)
        };

        Ok(ExecCommandResult {
            exit_code,
            stdout: stdout_cap.into_text(),
            stderr: stderr_cap.into_text(),
            stop,
        })
    }
}

/// The canonical form of `path`, without the `\\?\` prefix Windows adds,
/// so that `cmd` accepts it as a working directory.
async fn canonical(path: &Path) -> io::Result<PathBuf> {
    let canonical = fs::canonicalize(path).await?;
    Ok(dunce::simplified(&canonical).to_path_buf())
}
