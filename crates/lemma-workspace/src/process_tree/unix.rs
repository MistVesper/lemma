use std::io;
use std::process::ExitStatus;
use std::time::Duration;

use tokio::process::{Child, Command};
use tokio::time;

const STOP_GRACE: Duration = Duration::from_secs(2);
const GROUP_EXIT_POLL: Duration = Duration::from_millis(50);
const REAP_TIMEOUT: Duration = Duration::from_secs(2);

pub(crate) struct ProcessTree {
    pid: u32,
}

impl ProcessTree {
    pub(crate) fn spawn(command: &mut Command) -> io::Result<(Child, Self)> {
        let child = command.kill_on_drop(true).process_group(0).spawn()?;
        let pid = child.id().ok_or(io::ErrorKind::NotFound)?;
        Ok((child, Self { pid }))
    }

    pub(crate) fn kill_immediate(&self) {
        signal_group(self.pid, libc::SIGKILL);
    }

    fn signal_term(&self) {
        signal_group(self.pid, libc::SIGTERM);
    }

    fn group_exists(&self) -> bool {
        signal_group(self.pid, 0)
    }
}

pub(crate) async fn terminate_tree(
    tree: &ProcessTree,
    child: &mut Child,
    immediate: bool,
) -> Option<i32> {
    let exited = if immediate {
        None
    } else {
        stop_gracefully(tree, child).await
    };
    tree.kill_immediate();
    if let Some(status) = exited {
        return status.code();
    }
    let _ = time::timeout(REAP_TIMEOUT, child.wait()).await;
    None
}

fn signal_group(pid: u32, signal: libc::c_int) -> bool {
    let Ok(pgid) = i32::try_from(pid) else {
        return false;
    };
    if pgid <= 1 {
        return false;
    }
    // SAFETY: `kill` takes no pointers; `pgid` is above 1, so the negated id targets the process group created by `process_group(0)` and neither the caller's own group nor every process.
    unsafe { libc::kill(-pgid, signal) == 0 }
}

async fn stop_gracefully(tree: &ProcessTree, child: &mut Child) -> Option<ExitStatus> {
    tree.signal_term();
    let mut exited = None;
    let _ = time::timeout(STOP_GRACE, async {
        exited = child.wait().await.ok();
        while tree.group_exists() {
            time::sleep(GROUP_EXIT_POLL).await;
        }
    })
    .await;
    exited
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_that_name_no_single_process_group_are_never_signaled() {
        for pid in [0, 1, u32::MAX] {
            assert!(!signal_group(pid, 0), "{pid}");
        }
    }
}
