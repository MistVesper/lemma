use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Looks for programs through the variables and files of a host.
pub(in crate::tool) struct ShellSearch {
    pub(in crate::tool) variable: fn(&str) -> Option<OsString>,
    pub(in crate::tool) is_file: fn(&Path) -> bool,
}

impl ShellSearch {
    /// Where `program` would lie in each absolute directory of `PATH`, in search order.
    pub(super) fn on_path(&self, program: &str) -> Vec<PathBuf> {
        let path = (self.variable)("PATH").unwrap_or_default();
        env::split_paths(&path)
            .filter(|dir| dir.is_absolute())
            .map(|dir| dir.join(program))
            .collect()
    }

    pub(super) fn first_file(
        &self,
        candidates: impl IntoIterator<Item = PathBuf>,
    ) -> Option<PathBuf> {
        candidates.into_iter().find(|path| (self.is_file)(path))
    }
}
