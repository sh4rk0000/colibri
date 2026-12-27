//! What `coli` starts must end with it. A Mac or a Linux replaces `coli` by the program (`exec`); on Windows
//! the program is a child, and would go on alone when somebody kills `coli`: an editor, a script, or
//! `coli blocks` for a program that never ends. So it goes in a "job", that the system ends as a whole, with
//! all that it started itself, when we ask it or when our last handle goes away, whatever happens to us.

use std::process::Child;

#[cfg(windows)]
pub struct Together(*mut std::ffi::c_void);
// SAFETY: it is only a number, that every thread can use
#[cfg(windows)]
unsafe impl Send for Together {}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn CreateJobObjectW(rights: *const std::ffi::c_void, name: *const u16) -> *mut std::ffi::c_void;
    fn SetInformationJobObject(job: *mut std::ffi::c_void, what: i32, value: *const std::ffi::c_void, size: u32) -> i32;
    fn AssignProcessToJobObject(job: *mut std::ffi::c_void, process: *mut std::ffi::c_void) -> i32;
    fn TerminateJobObject(job: *mut std::ffi::c_void, code: u32) -> i32;
    fn CloseHandle(handle: *mut std::ffi::c_void) -> i32;
}
/// JOBOBJECT_EXTENDED_LIMIT_INFORMATION: only the flags are for us.
#[cfg(any(windows, test))]
#[repr(C)]
#[derive(Default)]
struct Limits {
    times: [i64; 2],
    flags: u32,
    sizes: [usize; 2],
    processes: u32,
    cores: usize,
    classes: [u32; 2],
    counts: [u64; 6],
    memory: [usize; 4],
}

#[cfg(windows)]
impl Together {
    pub fn new(child: &Child) -> Together {
        const EXTENDED_LIMITS: i32 = 9;
        const KILL_ON_JOB_CLOSE: u32 = 0x2000;
        let limits = Limits { flags: KILL_ON_JOB_CLOSE, ..Default::default() };
        let process = std::os::windows::io::AsRawHandle::as_raw_handle(child);
        // SAFETY: `limits` has the size and the fields that the system expects, and both handles are open.
        // If the system refuses, the program only lives as before.
        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            SetInformationJobObject(job, EXTENDED_LIMITS, (&raw const limits).cast(), size_of::<Limits>() as u32);
            AssignProcessToJobObject(job, process.cast());
            Together(job)
        }
    }
    /// Ends all of them.
    pub fn end(&self) {
        // SAFETY: the job is open until `drop`
        unsafe {
            TerminateJobObject(self.0, 1);
        }
    }
}
#[cfg(windows)]
impl Drop for Together {
    fn drop(&mut self) {
        // SAFETY: nobody uses it after this
        unsafe {
            CloseHandle(self.0);
        }
    }
}

#[cfg(not(windows))]
pub struct Together;
#[cfg(not(windows))]
impl Together {
    pub fn new(_: &Child) -> Together {
        Together
    }
    pub fn end(&self) {}
}

#[test]
fn the_limits_have_the_size_that_windows_expects() {
    assert_eq!((size_of::<Limits>(), std::mem::offset_of!(Limits, flags)), (144, 16));
}
