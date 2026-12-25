use std::env;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use tokio::process::Command;

#[cfg(windows)]
use crate::tool::powershell_script;
use crate::tool::shell_detection::{self, ShellSearch};

static INSTALLED: LazyLock<Vec<HostShell>> =
    LazyLock::new(|| shell_detection::installed_shells(&host_search()));

/// A shell of the host that runs commands. The default is the one every host has: the Command
/// Prompt on Windows, `sh` elsewhere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostShell {
    pub(super) id: &'static str,
    pub(super) label: &'static str,
    pub(super) program: PathBuf,
    /// Arguments before the command.
    pub(super) args: &'static [&'static str],
    pub(super) command_form: CommandForm,
}

/// How a shell takes the command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CommandForm {
    /// One argument with the command as it is.
    Argument,
    /// One argument with a script that keeps the exit code of the command.
    #[cfg(windows)]
    PowerShell,
    /// The rest of the command line, in quotes that `cmd /S` removes.
    #[cfg(windows)]
    CommandPrompt,
}

impl HostShell {
    /// The shells found on this host, the preferred one first and the default one last. The
    /// first call searches the file system, and later calls return what it found.
    #[must_use]
    pub fn installed() -> &'static [Self] {
        &INSTALLED
    }

    /// The installed shell with `id`, or the default shell when there is none.
    #[must_use]
    pub fn resolve(id: &str) -> Self {
        let mut installed = Self::installed().iter();
        let found = installed.find(|shell| shell.id == id);
        found.cloned().unwrap_or_default()
    }

    /// Identifier such as `pwsh` or `bash`.
    #[must_use]
    pub fn id(&self) -> &'static str {
        self.id
    }

    /// Name to display.
    #[must_use]
    pub fn label(&self) -> &'static str {
        self.label
    }

    pub(super) fn command(&self, command: &str) -> Command {
        let mut process = Command::new(&self.program);
        process.args(self.args);
        match self.command_form {
            CommandForm::Argument => process.arg(command),
            #[cfg(windows)]
            CommandForm::PowerShell => {
                process.arg(powershell_script::keeping_exit_code(command).as_ref())
            }
            #[cfg(windows)]
            CommandForm::CommandPrompt => process.raw_arg(format!("\"{command}\"")),
        };
        process
    }
}

impl Default for HostShell {
    fn default() -> Self {
        shell_detection::default_shell(&host_search())
    }
}

fn host_search() -> ShellSearch {
    ShellSearch {
        variable: |name| env::var_os(name),
        is_file: Path::is_file,
    }
}
