use std::{io::Result, path::Path, process::Command};

pub fn run_instead(program: &Path) -> Result<()> {
    let mut command = Command::new(program);
    command.args(std::env::args_os().skip(1));
    replace(command)
}

#[cfg(unix)]
fn replace(mut command: Command) -> Result<()> {
    use std::os::unix::process::CommandExt;
    Err(command.exec())
}

#[cfg(windows)]
fn replace(mut command: Command) -> Result<()> {
    windows::leave_ctrl_c_to_the_child();
    let mut child = command.spawn()?;
    windows::end_together(&child);
    let status = child.wait()?;
    std::process::exit(status.code().unwrap_or(1));
}

#[cfg(windows)]
mod windows {
    use std::{ffi::c_void, os::windows::io::AsRawHandle, process::Child, ptr::null};

    const EXTENDED_LIMITS: i32 = 9;
    const KILL_ON_CLOSE: u64 = 0x2000;
    const FREE_GRANDCHILDREN: u64 = 0x1000;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetConsoleCtrlHandler(
            handler: Option<unsafe extern "system" fn(u32) -> i32>,
            add: i32,
        ) -> i32;
        fn CreateJobObjectW(security: *const c_void, name: *const u16) -> *mut c_void;
        fn SetInformationJobObject(
            job: *mut c_void,
            kind: i32,
            data: *const c_void,
            size: u32,
        ) -> i32;
        fn AssignProcessToJobObject(job: *mut c_void, process: *mut c_void) -> i32;
    }

    unsafe extern "system" fn is_handled(event: u32) -> i32 {
        i32::from(event <= 1)
    }

    pub fn leave_ctrl_c_to_the_child() {
        unsafe {
            SetConsoleCtrlHandler(Some(is_handled), 1);
        }
    }

    pub fn end_together(child: &Child) {
        let mut limits = [0u64; 18];
        limits[2] = KILL_ON_CLOSE | FREE_GRANDCHILDREN;
        unsafe {
            let job = CreateJobObjectW(null(), null());
            let size = size_of_val(&limits) as u32;
            if !job.is_null()
                && SetInformationJobObject(job, EXTENDED_LIMITS, limits.as_ptr().cast(), size) != 0
            {
                AssignProcessToJobObject(job, child.as_raw_handle());
            }
        }
    }
}
