// A job owns the whole process tree (yt-dlp can spawn Deno, FFmpeg and FFprobe).
use std::{
    io,
    mem::size_of,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    os::windows::process::ChildExt,
    process::Child,
    ptr::null,
};
use windows_sys::Win32::System::JobObjects::*;

pub fn attach_and_resume(child: &Child) -> io::Result<OwnedHandle> {
    // SAFETY: null arguments request default security and an unnamed job.
    // The OwnedHandle closes it once. Both process and job stay alive throughout these calls.
    unsafe {
        let raw = CreateJobObjectW(null(), null());
        if raw.is_null() {
            return Err(io::Error::last_os_error());
        }
        let job = OwnedHandle::from_raw_handle(raw);
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if SetInformationJobObject(
            raw,
            JobObjectExtendedLimitInformation,
            (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        ) == 0
            || AssignProcessToJobObject(raw, child.as_raw_handle()) == 0
        {
            return Err(io::Error::last_os_error());
        }
        // Only run the executable after the entire process tree is contained.
        if windows_sys::Win32::System::Threading::ResumeThread(
            child.main_thread_handle().as_raw_handle(),
        ) == u32::MAX
        {
            return Err(io::Error::last_os_error());
        }
        Ok(job)
    }
}
