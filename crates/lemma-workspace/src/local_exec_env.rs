use std::io;
use std::path::{Component, Path, PathBuf};
use std::pin::pin;
use std::process::Stdio;
use std::time::Duration;

use tokio::{fs, time};

use crate::cancel_token::CancelToken;
use crate::exec_env::{CommandStop, ExecCommandResult, ExecEnv};
use crate::exec_environment::ExecEnvironment;
use crate::exec_error::ExecError;
use crate::host_shell::HostShell;
use crate::output_capture::OutputCapture;
use crate::process_tree::{self, ProcessTree};

const MAX_READ_FILE_BYTES: u64 = 2 * 1024 * 1024;
const PIPE_DRAIN_GRACE: Duration = Duration::from_millis(200);

/// Host execution environment confined to one or more root directories.
///
/// File paths and the directory a command starts in resolve through symlinks and
/// must land under a canonical root; a dangling link is refused. With one root,
/// relative paths and commands without a working directory start there; with
/// several, both need an absolute path. The forbidden directory is out of reach
/// except through a root inside it. A running command is otherwise unconfined; a
/// stopped or exited command's whole process tree ends.
#[derive(Debug)]
pub struct LocalExecEnv {
    roots: Vec<PathBuf>,
    forbidden_dir: Option<PathBuf>,
    environment: ExecEnvironment,
    cancel: CancelToken,
}

impl LocalExecEnv {
    /// Opens an environment confined to the canonical forms of `roots`, whose
    /// commands run with `environment` and stop when `cancel` fires. A `forbidden_dir`
    /// that does not exist is kept as given.
    ///
    /// # Errors
    ///
    /// [`io::ErrorKind::InvalidInput`] when `roots` is empty, and the
    /// [`io::Error`] when a root or `forbidden_dir` cannot be resolved, for example
    /// because a root does not exist.
    pub async fn open(
        roots: &[impl AsRef<Path>],
        forbidden_dir: Option<&Path>,
        environment: ExecEnvironment,
        cancel: CancelToken,
    ) -> io::Result<Self> {
        if roots.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "at least one root directory is required",
            ));
        }
        let mut canonical_roots = Vec::with_capacity(roots.len());
        for root in roots {
            canonical_roots.push(canonical(root.as_ref()).await?);
        }
        canonical_roots.sort_unstable_by(|a, b| a.as_os_str().cmp(b.as_os_str()));
        canonical_roots.dedup();
        let forbidden_dir = match forbidden_dir {
            Some(dir) => match canonical(dir).await {
                Err(e) if e.kind() == io::ErrorKind::NotFound => Some(dir.to_path_buf()),
                resolved => Some(resolved?),
            },
            None => None,
        };
        Ok(Self {
            roots: canonical_roots,
            forbidden_dir,
            environment,
            cancel,
        })
    }

    /// The canonical root directories, sorted and without duplicates.
    #[must_use]
    pub fn roots(&self) -> &[PathBuf] {
        &self.roots
    }

    /// The shell that runs commands.
    #[must_use]
    pub fn shell(&self) -> &HostShell {
        &self.environment.shell
    }

    async fn resolve(&self, path: &Path) -> Result<PathBuf, ExecError> {
        if path.components().any(|part| part == Component::ParentDir) {
            return Err(self.outside(path));
        }
        let target = match self.roots.as_slice() {
            _ if path.is_absolute() => path.to_path_buf(),
            [root] => root.join(path),
            _ => {
                return Err(ExecError::Validation(format!(
                    "relative path with several session directories: {}; pass an absolute path \
                     inside one of: {}",
                    path.display(),
                    self.roots_text()
                )));
            }
        };
        let mut existing = target.as_path();
        while fs::symlink_metadata(existing).await.is_err()
            && let Some(parent) = existing.parent()
        {
            existing = parent;
        }
        let mut resolved = canonical(existing)
            .await
            .map_err(|e| ExecError::Validation(format!("resolve {}: {e}", path.display())))?;
        let missing = target.strip_prefix(existing).map_err(|_| {
            ExecError::Validation(format!("resolve {}: prefix mismatch", path.display()))
        })?;
        resolved.extend(missing);
        self.check_access(path, &resolved)?;
        Ok(resolved)
    }

    fn check_access(&self, path: &Path, resolved: &Path) -> Result<(), ExecError> {
        let is_forbidden = |dir: &Path| {
            self.forbidden_dir
                .as_ref()
                .is_some_and(|forbidden| dir.starts_with(forbidden))
        };
        let mut containing = self
            .roots
            .iter()
            .filter(|root| resolved.starts_with(root))
            .peekable();
        if containing.peek().is_none() {
            return Err(self.outside(path));
        }
        if is_forbidden(resolved) && !containing.any(|root| is_forbidden(root)) {
            return Err(ExecError::Validation(format!(
                "path inside engine data directory is forbidden: {}",
                path.display()
            )));
        }
        Ok(())
    }

    async fn resolve_workdir(&self, workdir: Option<&Path>) -> Result<PathBuf, ExecError> {
        let Some(dir) = workdir else {
            return match self.roots.as_slice() {
                [root] => Ok(root.clone()),
                _ => Err(ExecError::Validation(format!(
                    "workdir is required with several session directories; pass an absolute path \
                     inside one of: {}",
                    self.roots_text()
                ))),
            };
        };
        let resolved = self.resolve(dir).await?;
        let is_dir = fs::metadata(&resolved)
            .await
            .is_ok_and(|meta| meta.is_dir());
        if is_dir {
            Ok(resolved)
        } else {
            Err(ExecError::Validation(format!(
                "workdir is not an existing directory: {}",
                dir.display()
            )))
        }
    }

    fn outside(&self, path: &Path) -> ExecError {
        ExecError::Validation(format!(
            "path outside session directories: {}; pass a path inside one of: {}",
            path.display(),
            self.roots_text()
        ))
    }

    fn roots_text(&self) -> String {
        let roots: Vec<_> = self.roots.iter().map(|dir| dir.to_string_lossy()).collect();
        roots.join(", ")
    }
}

impl ExecEnv for LocalExecEnv {
    async fn read_file(&self, path: &Path) -> Result<String, ExecError> {
        let resolved = self.resolve(path).await?;
        let meta = fs::metadata(&resolved)
            .await
            .map_err(|e| ExecError::Execution(format!("read {}: {e}", path.display())))?;
        if meta.len() > MAX_READ_FILE_BYTES {
            return Err(ExecError::Validation(format!(
                "{} is {} bytes, exceeding the 2 MB read_file limit; inspect ranges with the shell tool instead",
                path.display(),
                meta.len()
            )));
        }
        fs::read_to_string(&resolved)
            .await
            .map_err(|e| ExecError::Execution(format!("read {}: {e}", path.display())))
    }

    async fn write_file(&self, path: &Path, content: &str) -> Result<(), ExecError> {
        let resolved = self.resolve(path).await?;
        if let Some(parent) = resolved.parent() {
            fs::create_dir_all(parent).await.map_err(|e| {
                ExecError::Execution(format!("create dirs for {}: {e}", path.display()))
            })?;
        }
        fs::write(&resolved, content)
            .await
            .map_err(|e| ExecError::Execution(format!("write {}: {e}", path.display())))
    }

    async fn exec_command(
        &self,
        command: &str,
        workdir: Option<&Path>,
        timeout: Duration,
        on_output: &(dyn Fn(&str) + Send + Sync),
    ) -> Result<ExecCommandResult, ExecError> {
        let workdir = self.resolve_workdir(workdir).await?;
        let mut shell = self.environment.shell.command(command);
        shell
            .current_dir(workdir)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        self.environment.apply(&mut shell).await?;
        let (mut child, tree) = ProcessTree::spawn(&mut shell)
            .map_err(|e| ExecError::Execution(format!("spawn command: {e}")))?;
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
                    let mut terminate =
                        pin!(process_tree::terminate_tree(&tree, &mut child, immediate));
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
                tree.kill_immediate();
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
