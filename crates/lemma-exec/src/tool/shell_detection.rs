mod shell_search;
#[cfg(not(windows))]
mod unix;
#[cfg(windows)]
mod windows;

pub(super) use shell_search::ShellSearch;
#[cfg(not(windows))]
pub(super) use unix::{default_shell, installed_shells};
#[cfg(windows)]
pub(super) use windows::{default_shell, installed_shells};
