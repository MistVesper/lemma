#[cfg(not(windows))]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(not(windows))]
pub(crate) use unix::{ProcessTree, terminate_tree};
#[cfg(windows)]
pub(crate) use windows::{ProcessTree, terminate_tree};
