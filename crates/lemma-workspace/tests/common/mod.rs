#![allow(dead_code)]

use std::error::Error;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

use lemma_workspace::{CancelToken, ExecEnvironment, LocalExecEnv};
use uuid::Uuid;

pub(crate) struct Workspace(pub(crate) PathBuf);

impl Workspace {
    pub(crate) fn new() -> Result<Self, Box<dyn Error>> {
        let root = env::temp_dir().join(format!("lemma-tool-test-{}", Uuid::new_v4()));
        fs::create_dir_all(&root)?;
        Ok(Self(root))
    }

    pub(crate) async fn env(&self) -> io::Result<LocalExecEnv> {
        LocalExecEnv::open(
            &[&self.0],
            None,
            ExecEnvironment::default(),
            CancelToken::new(),
        )
        .await
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Links `link` to the directory `target`; on Windows a junction, which needs no privilege.
#[cfg(unix)]
pub(crate) fn link_dir(target: &Path, link: &Path) -> io::Result<()> {
    use std::os::unix::fs::symlink;

    symlink(target, link)
}

#[cfg(windows)]
pub(crate) fn link_dir(target: &Path, link: &Path) -> io::Result<()> {
    use std::process::{Command, Stdio};

    let status = Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .stdout(Stdio::null())
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("mklink /J exited with {status}")))
    }
}
