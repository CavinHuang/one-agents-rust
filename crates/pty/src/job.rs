//! Process-tree ownership wrapper.
//! On Windows, assigns the spawned PTY child process to a Win32 Job Object with
//! `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` so closing or terminating the session
//! atomically kills `codex.exe`, shells, and MCP child processes before worktree cleanup.

#[cfg(windows)]
mod platform {
    use std::mem::{size_of, zeroed};
    use std::ptr::null_mut;

    use windows_sys::Win32::Foundation::{CloseHandle, FALSE, HANDLE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject, TerminateJobObject,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE,
    };

    use crate::error::PtyError;

    pub struct ProcessTreeGuard {
        job: HANDLE,
    }

    // SAFETY: Win32 HANDLEs can be sent across threads when access is synchronized.
    unsafe impl Send for ProcessTreeGuard {}
    unsafe impl Sync for ProcessTreeGuard {}

    impl ProcessTreeGuard {
        pub fn attach(pid: Option<u32>) -> Result<Self, PtyError> {
            unsafe {
                let job = CreateJobObjectW(null_mut(), null_mut());
                if job.is_null() {
                    return Err(PtyError::SpawnFailed("CreateJobObjectW returned null".into()));
                }

                let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = zeroed();
                info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                let ok = SetInformationJobObject(
                    job,
                    JobObjectExtendedLimitInformation,
                    &info as *const _ as *const _,
                    size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                );
                if ok == 0 {
                    CloseHandle(job);
                    return Err(PtyError::SpawnFailed(
                        "SetInformationJobObject(KILL_ON_JOB_CLOSE) failed".into(),
                    ));
                }

                if let Some(pid) = pid {
                    let proc_handle =
                        OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, FALSE, pid);
                    if !proc_handle.is_null() {
                        let assigned = AssignProcessToJobObject(job, proc_handle);
                        CloseHandle(proc_handle);
                        if assigned == 0 {
                            eprintln!(
                                "[one-pty] AssignProcessToJobObject failed for pid {pid}; process may already be in a nested job or exited"
                            );
                        }
                    }
                }

                Ok(Self { job })
            }
        }

        pub fn terminate(&self) -> Result<(), PtyError> {
            unsafe {
                if !self.job.is_null() {
                    let ok = TerminateJobObject(self.job, 1);
                    if ok == 0 {
                        return Err(PtyError::TerminateFailed(
                            "TerminateJobObject returned 0".into(),
                        ));
                    }
                }
            }
            Ok(())
        }
    }

    impl Drop for ProcessTreeGuard {
        fn drop(&mut self) {
            unsafe {
                if !self.job.is_null() {
                    CloseHandle(self.job);
                    self.job = null_mut();
                }
            }
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use std::process::Command;

    use crate::error::PtyError;

    pub struct ProcessTreeGuard {
        pid: Option<u32>,
    }

    impl ProcessTreeGuard {
        pub fn attach(pid: Option<u32>) -> Result<Self, PtyError> {
            Ok(Self { pid })
        }

        pub fn terminate(&self) -> Result<(), PtyError> {
            if let Some(pid) = self.pid {
                // Best-effort kill process group and direct child on POSIX
                let pid_str = pid.to_string();
                let _ = Command::new("pkill")
                    .args(["-9", "-P", &pid_str])
                    .status();
                let _ = Command::new("pkill")
                    .args(["-9", "-g", &pid_str])
                    .status();
                let _ = Command::new("sh")
                    .args(["-c", &format!("kill -9 -{pid} {pid} 2>/dev/null || true")])
                    .status();
            }
            Ok(())
        }
    }
}

pub use platform::ProcessTreeGuard;
