#[cfg(not(windows))]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(not(windows))]
pub(crate) use unix::{ProcessTree, SHELL, shell_command, terminate_tree};
#[cfg(windows)]
pub(crate) use windows::{ProcessTree, SHELL, shell_command, terminate_tree};
