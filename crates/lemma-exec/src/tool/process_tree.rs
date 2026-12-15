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
    use std::io;
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::ptr::{self, NonNull};

    use tokio::process::{Child, Command};
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
    };
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject, TerminateJobObject,
    };
    use windows_sys::Win32::System::Threading::{
        CREATE_SUSPENDED, OpenThread, ResumeThread, THREAD_SUSPEND_RESUME,
    };
    use windows_sys::core::BOOL;

    pub(crate) const SHELL: &str = "cmd";

    pub(crate) struct ProcessTree {
        job: OwnedHandle,
    }

    pub(crate) fn shell_command(command: &str) -> Command {
        let mut cmd = Command::new(SHELL);
        cmd.arg("/C").arg(command);
        cmd
    }

    impl ProcessTree {
        pub(crate) fn spawn(command: &mut Command) -> io::Result<(Child, Self)> {
            let child = command
                .kill_on_drop(true)
                .creation_flags(CREATE_SUSPENDED)
                .spawn()?;
            let tree = Self::contain(&child)?;
            Ok((child, tree))
        }

        fn contain(child: &Child) -> io::Result<Self> {
            let process = child.raw_handle().ok_or(io::ErrorKind::NotFound)?;
            let pid = child.id().ok_or(io::ErrorKind::NotFound)?;
            let tree = Self {
                job: create_kill_on_close_job()?,
            };
            // SAFETY: `tree.job` is a live Job Object handle and `process` is the live process handle of `child`.
            win32_result(unsafe { AssignProcessToJobObject(tree.job.as_raw_handle(), process) })?;
            resume_threads(pid)?;
            Ok(tree)
        }

        pub(crate) fn kill_immediate(&self) {
            // SAFETY: `self.job` is a live Job Object handle owned by this tree.
            unsafe {
                TerminateJobObject(self.job.as_raw_handle(), 1);
            }
        }
    }

    fn create_kill_on_close_job() -> io::Result<OwnedHandle> {
        // SAFETY: Null security attributes and a null name create an anonymous Job Object.
        let raw = unsafe { CreateJobObjectW(ptr::null(), ptr::null()) };
        let raw = NonNull::new(raw).ok_or_else(io::Error::last_os_error)?;
        // SAFETY: `raw` is a new Job Object handle that nothing else owns.
        let job = unsafe { OwnedHandle::from_raw_handle(raw.as_ptr()) };
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let size =
            u32::try_from(size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>()).unwrap_or_default();
        // SAFETY: `info` points to a valid `JOBOBJECT_EXTENDED_LIMIT_INFORMATION` of `size` bytes.
        win32_result(unsafe {
            SetInformationJobObject(
                job.as_raw_handle(),
                JobObjectExtendedLimitInformation,
                ptr::from_ref(&info).cast(),
                size,
            )
        })?;
        Ok(job)
    }

    fn resume_threads(pid: u32) -> io::Result<()> {
        // SAFETY: A system-wide thread snapshot takes no pointers.
        let raw = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
        if raw == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `raw` is a new snapshot handle that nothing else owns.
        let snapshot = unsafe { OwnedHandle::from_raw_handle(raw) };
        let mut entry = THREADENTRY32 {
            dwSize: u32::try_from(size_of::<THREADENTRY32>()).unwrap_or_default(),
            ..THREADENTRY32::default()
        };
        let mut resumed = false;
        // SAFETY: `entry` is a `THREADENTRY32` whose `dwSize` holds its size.
        let mut listed = unsafe { Thread32First(snapshot.as_raw_handle(), &raw mut entry) };
        while listed != 0 {
            if entry.th32OwnerProcessID == pid {
                resume_thread(entry.th32ThreadID)?;
                resumed = true;
            }
            // SAFETY: `entry` is a `THREADENTRY32` whose `dwSize` holds its size.
            listed = unsafe { Thread32Next(snapshot.as_raw_handle(), &raw mut entry) };
        }
        if resumed {
            Ok(())
        } else {
            Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("no thread of process {pid} to resume"),
            ))
        }
    }

    fn resume_thread(thread_id: u32) -> io::Result<()> {
        // SAFETY: `OpenThread` takes no pointers and returns null on failure.
        let raw = unsafe { OpenThread(THREAD_SUSPEND_RESUME, 0, thread_id) };
        let raw = NonNull::new(raw).ok_or_else(io::Error::last_os_error)?;
        // SAFETY: `raw` is a new thread handle that nothing else owns.
        let thread = unsafe { OwnedHandle::from_raw_handle(raw.as_ptr()) };
        // SAFETY: `thread` is a live thread handle opened with `THREAD_SUSPEND_RESUME`.
        if unsafe { ResumeThread(thread.as_raw_handle()) } == u32::MAX {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    fn win32_result(ok: BOOL) -> io::Result<()> {
        if ok == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use std::io;

    use tokio::process::{Child, Command};

    pub(crate) const SHELL: &str = "sh";

    pub(crate) struct ProcessTree {
        pid: u32,
    }

    pub(crate) fn shell_command(command: &str) -> Command {
        let mut cmd = Command::new(SHELL);
        cmd.arg("-c").arg(command);
        cmd
    }

    impl ProcessTree {
        pub(crate) fn spawn(command: &mut Command) -> io::Result<(Child, Self)> {
            let child = command.kill_on_drop(true).process_group(0).spawn()?;
            let pid = child.id().ok_or(io::ErrorKind::NotFound)?;
            Ok((child, Self { pid }))
        }

        pub(crate) fn signal_term(&self) {
            signal_group(self.pid, libc::SIGTERM);
        }

        pub(crate) fn group_exists(&self) -> bool {
            signal_group(self.pid, 0)
        }

        pub(crate) fn kill_immediate(&self) {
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
    tree: &ProcessTree,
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

    tree.kill_immediate();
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
