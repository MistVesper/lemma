use std::env;
use std::ffi::OsString;
use std::path::PathBuf;

use tokio::fs;
use tokio::process::Command;

use crate::tool::host_shell::HostShell;
use crate::tool::tool_error::ToolError;

/// The shell of a command and the changes to the environment that it inherits from the engine
/// process.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExecEnvironment {
    /// Shell that runs commands.
    pub shell: HostShell,
    /// Directories searched for executables before those in `PATH`, in search order.
    pub extra_path: Vec<PathBuf>,
    /// Names and values to set; a `PATH` here replaces the one of the host.
    pub variables: Vec<(String, String)>,
    /// `HOME` when `variables` does not set it.
    pub fallback_home: Option<PathBuf>,
    /// `TMPDIR` when `variables` does not set it; created before a command runs.
    pub fallback_tmpdir: Option<PathBuf>,
}

impl ExecEnvironment {
    /// Applies the changes to the environment to `command`.
    ///
    /// # Errors
    ///
    /// [`ToolError::Execution`] when the fallback `TMPDIR` cannot be created or a directory
    /// cannot be part of `PATH`.
    pub(crate) async fn apply(&self, command: &mut Command) -> Result<(), ToolError> {
        if let Some(home) = &self.fallback_home
            && !self.sets("HOME")
        {
            command.env("HOME", home);
        }
        if let Some(tmpdir) = &self.fallback_tmpdir
            && !self.sets("TMPDIR")
        {
            fs::create_dir_all(tmpdir).await.map_err(|e| {
                ToolError::Execution(format!("create TMPDIR {}: {e}", tmpdir.display()))
            })?;
            command.env("TMPDIR", tmpdir);
        }
        for (key, value) in &self.variables {
            if !same_variable(key, "PATH") {
                command.env(key, value);
            }
        }
        if let Some(path) = self.path()? {
            command.env("PATH", path);
        }
        Ok(())
    }

    fn sets(&self, name: &str) -> bool {
        self.variables
            .iter()
            .any(|(key, _)| same_variable(key, name))
    }

    /// The `PATH` to set, or `None` to inherit the one of the host unchanged.
    fn path(&self) -> Result<Option<OsString>, ToolError> {
        let own = self
            .variables
            .iter()
            .rfind(|(key, _)| same_variable(key, "PATH"))
            .map(|(_, value)| OsString::from(value));
        if self.extra_path.is_empty() && own.is_none() {
            return Ok(None);
        }
        let base = own.or_else(|| env::var_os("PATH"));
        let base = base.iter().flat_map(env::split_paths);
        env::join_paths(self.extra_path.iter().cloned().chain(base))
            .map(Some)
            .map_err(|e| ToolError::Execution(format!("compose PATH: {e}")))
    }
}

/// Whether two names denote one variable of the host, which on Windows ignores case.
fn same_variable(key: &str, name: &str) -> bool {
    if cfg!(windows) {
        key.eq_ignore_ascii_case(name)
    } else {
        key == name
    }
}
