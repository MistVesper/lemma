mod shell_search;
#[cfg(not(windows))]
mod unix;
#[cfg(windows)]
mod windows;

pub(crate) use shell_search::ShellSearch;
#[cfg(not(windows))]
pub(crate) use unix::{default_shell, installed_shells};
#[cfg(windows)]
pub(crate) use windows::{default_shell, installed_shells};
