use std::process::ExitStatus;
use std::time::Duration;

use tokio::process::Child;
use tokio::time;

#[cfg(not(windows))]
const STOP_GRACE: Duration = Duration::from_secs(2);
#[cfg(not(windows))]
const GROUP_EXIT_POLL: Duration = Duration::from_millis(50);

#[cfg(windows)]
mod imp {
    use std::{mem, ptr};

    use tokio::process::{Child, Command};
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject, TerminateJobObject,
    };

    pub(crate) const SHELL: &str = "cmd";

    struct JobHandle(HANDLE);

    // SAFETY: Win32 kernel Job Object handles are thread-safe kernel references.
    unsafe impl Send for JobHandle {}
    // SAFETY: Win32 kernel Job Object handles are thread-safe kernel references.
    unsafe impl Sync for JobHandle {}

    impl Drop for JobHandle {
        fn drop(&mut self) {
            // SAFETY: `self.0` is a valid non-null Job Object handle owned exclusively by `JobHandle`.
            unsafe {
                CloseHandle(self.0);
            }
        }
    }

    pub(crate) struct ProcessTree {
        job: Option<JobHandle>,
        pid: u32,
    }

    pub(crate) fn shell_command(command: &str) -> Command {
        let mut cmd = Command::new(SHELL);
        cmd.arg("/C").arg(command);
        cmd
    }

    impl ProcessTree {
        pub(crate) fn bind(child: &Child, pid: u32) -> Self {
            let job = create_kill_on_close_job().and_then(|job| {
                let raw = child.raw_handle()?;
                // SAFETY: `job.0` is a live Job Object handle and `raw` is the live process handle of `child`.
                let assigned = unsafe { AssignProcessToJobObject(job.0, raw) };
                (assigned != 0).then_some(job)
            });
            Self { job, pid }
        }

        #[cfg(test)]
        pub(super) fn without_job(pid: u32) -> Self {
            Self { job: None, pid }
        }

        pub(crate) async fn kill_immediate(&mut self) {
            if let Some(job) = self.job.take() {
                // SAFETY: `job.0` is a live Job Object handle owned by `job`.
                unsafe {
                    TerminateJobObject(job.0, 1);
                }
                drop(job);
            } else {
                let _ = Command::new("taskkill")
                    .args(["/T", "/F", "/PID", &self.pid.to_string()])
                    .output()
                    .await;
            }
        }
    }

    fn create_kill_on_close_job() -> Option<JobHandle> {
        // SAFETY: Passing null security attributes and null name creates an anonymous Job Object.
        let handle = ptr::NonNull::new(unsafe { CreateJobObjectW(ptr::null(), ptr::null()) })?;
        let job = JobHandle(handle.as_ptr());
        // SAFETY: `JOBOBJECT_EXTENDED_LIMIT_INFORMATION` is a plain C struct valid when zero-initialized.
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { mem::zeroed() };
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let size = u32::try_from(mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>())
            .unwrap_or_default();
        // SAFETY: `info` points to a valid `JOBOBJECT_EXTENDED_LIMIT_INFORMATION` of `size` bytes.
        let ok = unsafe {
            SetInformationJobObject(
                job.0,
                JobObjectExtendedLimitInformation,
                ptr::from_ref(&info).cast(),
                size,
            )
        };
        (ok != 0).then_some(job)
    }
}

#[cfg(not(windows))]
mod imp {
    use tokio::process::{Child, Command};

    pub(crate) const SHELL: &str = "sh";

    pub(crate) struct ProcessTree {
        pid: u32,
    }

    pub(crate) fn shell_command(command: &str) -> Command {
        let mut cmd = Command::new(SHELL);
        cmd.arg("-c").arg(command).process_group(0);
        cmd
    }

    impl ProcessTree {
        pub(crate) fn bind(_child: &Child, pid: u32) -> Self {
            Self { pid }
        }

        pub(crate) fn signal_term(&self) {
            signal_group(self.pid, libc::SIGTERM);
        }

        pub(crate) fn group_exists(&self) -> bool {
            signal_group(self.pid, 0)
        }

        pub(crate) async fn kill_immediate(&mut self) {
            signal_group(self.pid, libc::SIGKILL);
        }
    }

    fn signal_group(pid: u32, signal: libc::c_int) -> bool {
        // SAFETY: `kill` takes no pointers; the negated id targets the process group created by `process_group(0)`.
        unsafe { libc::kill(-pid.cast_signed(), signal) == 0 }
    }
}

pub(crate) use imp::{ProcessTree, SHELL, shell_command};

pub(crate) async fn terminate_tree(
    tree: &mut ProcessTree,
    child: &mut Child,
    immediate: bool,
) -> Option<i32> {
    #[cfg(not(windows))]
    let exited = if immediate {
        None
    } else {
        stop_gracefully(tree, child).await
    };
    #[cfg(windows)]
    let exited: Option<ExitStatus> = {
        let _ = immediate;
        None
    };

    tree.kill_immediate().await;
    if let Some(status) = exited {
        return status.code();
    }
    let _ = time::timeout(Duration::from_secs(2), child.wait()).await;
    None
}

#[cfg(not(windows))]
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
    #[cfg(windows)]
    use std::error::Error;

    #[cfg(windows)]
    #[tokio::test]
    async fn kill_immediate_handles_bound_job_and_taskkill_fallback() -> Result<(), Box<dyn Error>>
    {
        let mut proc = super::shell_command("ping -n 30 127.0.0.1 >nul").spawn()?;
        let pid = proc.id().unwrap_or(0);
        let mut bound = super::ProcessTree::bind(&proc, pid);
        bound.kill_immediate().await;
        let _ = proc.wait().await;
        let mut fallback = super::ProcessTree::without_job(u32::MAX);
        fallback.kill_immediate().await;
        Ok(())
    }
}
