use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr::{self, NonNull};
use std::time::Duration;

use tokio::process::{Child, Command};
use tokio::time;
use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CREATE_TOOLHELP_SNAPSHOT_FLAGS, CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32,
    Thread32First, Thread32Next,
};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    SetInformationJobObject, TerminateJobObject,
};
use windows_sys::Win32::System::Threading::{
    CREATE_SUSPENDED, OpenThread, ResumeThread, THREAD_ACCESS_RIGHTS, THREAD_SUSPEND_RESUME,
};
use windows_sys::core::BOOL;

const REAP_TIMEOUT: Duration = Duration::from_secs(2);

pub(crate) struct ProcessTree {
    job: OwnedHandle,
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

    pub(crate) fn kill_immediate(&self) {
        // SAFETY: `self.job` is a live Job Object handle owned by this tree.
        unsafe {
            TerminateJobObject(self.job.as_raw_handle(), 1);
        }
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
}

pub(crate) async fn terminate_tree(
    tree: &ProcessTree,
    child: &mut Child,
    _immediate: bool,
) -> Option<i32> {
    tree.kill_immediate();
    let _ = time::timeout(REAP_TIMEOUT, child.wait()).await;
    None
}

fn create_kill_on_close_job() -> io::Result<OwnedHandle> {
    // SAFETY: Null security attributes and a null name create an anonymous Job Object.
    let raw = unsafe { CreateJobObjectW(ptr::null(), ptr::null()) };
    let raw = NonNull::new(raw).ok_or_else(io::Error::last_os_error)?;
    // SAFETY: `raw` is a new Job Object handle that nothing else owns.
    let job = unsafe { OwnedHandle::from_raw_handle(raw.as_ptr()) };
    let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    let size = const { struct_size::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() };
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

/// The size of `T` as the Win32 API takes it.
const fn struct_size<T>() -> u32 {
    assert!(
        size_of::<T>() <= u32::MAX as usize,
        "a Win32 structure fits in u32 bytes"
    );
    size_of::<T>() as u32
}

fn win32_result(ok: BOOL) -> io::Result<()> {
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

fn resume_threads(pid: u32) -> io::Result<()> {
    let snapshot = toolhelp_snapshot(TH32CS_SNAPTHREAD, 0)?;
    let mut entry = THREADENTRY32 {
        dwSize: const { struct_size::<THREADENTRY32>() },
        ..THREADENTRY32::default()
    };
    let mut resumed = false;
    // SAFETY: `entry` is a `THREADENTRY32` whose `dwSize` holds its size.
    let mut listed = unsafe { Thread32First(snapshot.as_raw_handle(), &raw mut entry) };
    while listed != 0 {
        if entry.th32OwnerProcessID == pid {
            resume_thread(&open_thread(THREAD_SUSPEND_RESUME, entry.th32ThreadID)?)?;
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

fn toolhelp_snapshot(flags: CREATE_TOOLHELP_SNAPSHOT_FLAGS, pid: u32) -> io::Result<OwnedHandle> {
    // SAFETY: `CreateToolhelp32Snapshot` takes no pointers.
    let raw = unsafe { CreateToolhelp32Snapshot(flags, pid) };
    if raw == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `raw` is a new snapshot handle that nothing else owns.
    Ok(unsafe { OwnedHandle::from_raw_handle(raw) })
}

fn open_thread(access: THREAD_ACCESS_RIGHTS, thread_id: u32) -> io::Result<OwnedHandle> {
    // SAFETY: `OpenThread` takes no pointers and returns null on failure.
    let raw = unsafe { OpenThread(access, 0, thread_id) };
    let raw = NonNull::new(raw).ok_or_else(io::Error::last_os_error)?;
    // SAFETY: `raw` is a new thread handle that nothing else owns.
    Ok(unsafe { OwnedHandle::from_raw_handle(raw.as_ptr()) })
}

fn resume_thread(thread: &OwnedHandle) -> io::Result<()> {
    // SAFETY: `thread` is a live thread handle.
    if unsafe { ResumeThread(thread.as_raw_handle()) } == u32::MAX {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use windows_sys::Win32::Foundation::{ERROR_ACCESS_DENIED, SetLastError};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::TH32CS_SNAPMODULE;
    use windows_sys::Win32::System::Threading::{
        GetCurrentThreadId, THREAD_QUERY_LIMITED_INFORMATION,
    };

    use super::*;

    #[test]
    fn win32_result_reports_the_last_os_error() {
        // SAFETY: `SetLastError` takes no pointers.
        unsafe { SetLastError(ERROR_ACCESS_DENIED) };

        let result = win32_result(0).map_err(|error| error.kind());

        assert_eq!(result, Err(io::ErrorKind::PermissionDenied));
    }

    #[test]
    fn resume_threads_fails_for_an_unassigned_pid() {
        let result = resume_threads(u32::MAX).map_err(|error| error.kind());

        assert_eq!(result, Err(io::ErrorKind::NotFound));
    }

    #[test]
    fn toolhelp_snapshot_fails_for_a_missing_process() {
        let result = toolhelp_snapshot(TH32CS_SNAPMODULE, u32::MAX).map(drop);

        assert!(result.is_err());
    }

    #[test]
    fn resume_thread_fails_without_resume_access() -> io::Result<()> {
        // SAFETY: `GetCurrentThreadId` takes no arguments.
        let thread_id = unsafe { GetCurrentThreadId() };
        let thread = open_thread(THREAD_QUERY_LIMITED_INFORMATION, thread_id)?;

        let result = resume_thread(&thread).map_err(|error| error.kind());

        assert_eq!(result, Err(io::ErrorKind::PermissionDenied));
        Ok(())
    }
}
