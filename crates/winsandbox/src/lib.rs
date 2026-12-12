//! Windows-only launcher for a trusted executable with untrusted document input.
use std::{
    io::{self, PipeReader, PipeWriter},
    os::windows::{
        ffi::OsStrExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::Path,
    ptr::{null, null_mut},
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::*,
    Security::{Isolation::*, *},
    System::{
        JobObjects::*, Threading::*, WindowsProgramming::PROCESS_CREATION_CHILD_PROCESS_RESTRICTED,
    },
};

fn check(ok: i32) -> io::Result<()> {
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

struct Sid(PSID);
struct Profile(Vec<u16>);
impl Drop for Profile {
    fn drop(&mut self) {
        // SAFETY: name owned until call returns, only a profile we created.
        unsafe {
            let hr = DeleteAppContainerProfile(self.0.as_ptr());
            if hr < 0 {
                eprintln!("AppContainer cleanup failed: {hr:#x}");
            }
        }
    }
}
impl Drop for Sid {
    fn drop(&mut self) {
        // SAFETY: this launch-local SID came from CreateAppContainerProfile and is uniquely owned.
        unsafe {
            FreeSid(self.0);
        }
    }
}
struct Attributes(Vec<usize>);
impl Drop for Attributes {
    fn drop(&mut self) {
        // SAFETY: only constructed after successful initialization. The backing allocation has not moved.
        unsafe {
            DeleteProcThreadAttributeList(self.0.as_mut_ptr().cast());
        }
    }
}
pub struct Process {
    process: OwnedHandle,
    job: Option<OwnedHandle>,
    _profile: Profile,
    pub stdin: Option<PipeWriter>,
    pub stdout: Option<PipeReader>,
}
impl Process {
    pub fn wait(&self, timeout: Duration) -> io::Result<Option<u32>> {
        let mut code = 0;
        // SAFETY: self owns the process handle throughout the wait and code is a live DWORD on this thread.
        unsafe {
            match WaitForSingleObject(
                self.process.as_raw_handle(),
                timeout.as_millis().min(u32::MAX as u128 - 1) as u32,
            ) {
                WAIT_TIMEOUT => Ok(None),
                WAIT_OBJECT_0 => {
                    check(GetExitCodeProcess(self.process.as_raw_handle(), &mut code))?;
                    Ok(Some(code))
                }
                _ => Err(io::Error::last_os_error()),
            }
        }
    }
    pub fn stop(&self) {
        // SAFETY: this handle is owned by self and is never reused before the wait.
        unsafe {
            TerminateProcess(self.process.as_raw_handle(), 1);
        }
        if !matches!(self.wait(Duration::from_secs(2)), Ok(Some(_))) {
            eprintln!("Renderer termination not confirmed");
        }
    }
}
impl Drop for Process {
    fn drop(&mut self) {
        drop(self.job.take());
        self.stop();
    }
}

fn check_token(process: &OwnedHandle) -> io::Result<()> {
    let mut token = null_mut();
    let mut value = 0u32;
    let mut returned = 0;
    // SAFETY: the borrowed process stays live. On success the new token has one owner.
    // TokenIsAppContainer writes one DWORD into a stack local before returning on this thread.
    unsafe {
        check(OpenProcessToken(
            process.as_raw_handle(),
            TOKEN_QUERY,
            &mut token,
        ))?;
        let token = OwnedHandle::from_raw_handle(token);
        check(GetTokenInformation(
            token.as_raw_handle(),
            TokenIsAppContainer,
            (&raw mut value).cast(),
            4,
            &mut returned,
        ))?;
    }
    if returned != 4 || value != 1 {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(())
}

pub fn launch(exe: &Path, args: &str) -> io::Result<Process> {
    if !exe.is_absolute() || args.contains(['\0', '"']) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut app: Vec<u16> = exe.as_os_str().encode_wide().collect();
    if app.contains(&0) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    app.push(0);
    let mut command: Vec<u16> = format!("otherwise.exe {args}\0").encode_utf16().collect();
    static SERIAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let serial = SERIAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let name: Vec<u16> = format!(
        "Otherwise.Reader.{}.{}.{serial}\0",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(io::Error::other)?
            .as_nanos()
    )
    .encode_utf16()
    .collect();
    let mut sid = null_mut();
    // SAFETY: name is NUL terminated and sid receives an owned allocation on success, in this thread.
    let hr = unsafe {
        CreateAppContainerProfile(
            name.as_ptr(),
            name.as_ptr(),
            name.as_ptr(),
            null(),
            0,
            &mut sid,
        )
    };
    if hr < 0 {
        return Err(io::Error::from_raw_os_error(hr));
    }
    let sid = Sid(sid);
    let profile = Profile(name);
    let caps = SECURITY_CAPABILITIES {
        AppContainerSid: sid.0,
        ..Default::default()
    };
    let policy = PROCESS_CREATION_CHILD_PROCESS_RESTRICTED;
    let (reader, stdin) = io::pipe()?;
    let (stdout, writer) = io::pipe()?;
    // SAFETY: the new job is uniquely owned. The kernel copies limits during this call.
    let job = unsafe {
        let raw = CreateJobObjectW(null(), null());
        if raw.is_null() {
            return Err(io::Error::last_os_error());
        }
        let job = OwnedHandle::from_raw_handle(raw);
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags =
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_PROCESS_MEMORY;
        limits.ProcessMemoryLimit = 256 * 1024 * 1024;
        check(SetInformationJobObject(
            raw,
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size_of_val(&limits) as u32,
        ))?;
        job
    };
    let jobs = [job.as_raw_handle()];
    let handles = [reader.as_raw_handle(), writer.as_raw_handle()];
    let mut size = 0;
    let mut pi = PROCESS_INFORMATION::default();
    let mut startup = STARTUPINFOEXW::default();
    startup.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
    startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
    startup.StartupInfo.hStdInput = handles[0];
    startup.StartupInfo.hStdOutput = handles[1];
    startup.StartupInfo.hStdError = handles[1];
    static SPAWN: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let guard = SPAWN
        .lock()
        .map_err(|_| io::Error::other("launcher unavailable"))?;
    // SAFETY: all handles, SID and attribute values are launch-thread locals and outlive the list.
    // The aligned allocation stays fixed through CreateProcessW. Both wide strings are terminated,
    // command is writable, and pi transfers its two initialized handles only on success.
    unsafe {
        for h in handles {
            check(SetHandleInformation(
                h,
                HANDLE_FLAG_INHERIT,
                HANDLE_FLAG_INHERIT,
            ))?;
        }
        InitializeProcThreadAttributeList(null_mut(), 4, 0, &mut size);
        if size == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut storage = vec![0usize; size.div_ceil(size_of::<usize>())];
        let list = storage.as_mut_ptr().cast();
        check(InitializeProcThreadAttributeList(list, 4, 0, &mut size))?;
        let _attributes = Attributes(storage);
        for (key, value, len) in [
            (
                PROC_THREAD_ATTRIBUTE_JOB_LIST,
                jobs.as_ptr().cast(),
                size_of_val(&jobs),
            ),
            (
                PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES,
                (&raw const caps).cast(),
                size_of_val(&caps),
            ),
            (
                PROC_THREAD_ATTRIBUTE_CHILD_PROCESS_POLICY,
                (&raw const policy).cast(),
                size_of_val(&policy),
            ),
            (
                PROC_THREAD_ATTRIBUTE_HANDLE_LIST,
                handles.as_ptr().cast(),
                size_of_val(&handles),
            ),
        ] {
            check(UpdateProcThreadAttribute(
                list,
                0,
                key as usize,
                value,
                len,
                null_mut(),
                null(),
            ))?;
        }
        startup.lpAttributeList = list;
        let env: Vec<u16> = [
            "SystemRoot",
            "SystemDrive",
            "USERPROFILE",
            "LOCALAPPDATA",
            "APPDATA",
            "TEMP",
            "TMP",
        ]
        .iter()
        .filter_map(|key| std::env::var(key).ok().map(|v| format!("{key}={v}\0")))
        .collect::<String>()
        .encode_utf16()
        .chain([0])
        .collect();
        let cwd: Vec<u16> = format!(
            "{}\\System32\0",
            std::env::var("SystemRoot").map_err(io::Error::other)?
        )
        .encode_utf16()
        .collect();
        check(CreateProcessW(
            app.as_ptr(),
            command.as_mut_ptr(),
            null(),
            null(),
            1,
            DETACHED_PROCESS
                | CREATE_SUSPENDED
                | EXTENDED_STARTUPINFO_PRESENT
                | CREATE_UNICODE_ENVIRONMENT,
            env.as_ptr().cast(),
            cwd.as_ptr(),
            &startup.StartupInfo,
            &mut pi,
        ))?;
    }
    drop(reader);
    drop(writer);
    drop(guard);
    // SAFETY: pi contains unique handles from successful creation. All objects stay live on
    // the launching thread until assignment. The child is suspended until token validation.
    unsafe {
        let process = OwnedHandle::from_raw_handle(pi.hProcess);
        let thread = OwnedHandle::from_raw_handle(pi.hThread);
        let child = Process {
            process,
            _profile: profile,
            job: Some(job),
            stdin: Some(stdin),
            stdout: Some(stdout),
        };
        check_token(&child.process)?;
        let mut policy_bits = 0u32;
        check(GetProcessMitigationPolicy(
            child.process.as_raw_handle(),
            ProcessChildProcessPolicy,
            (&raw mut policy_bits).cast(),
            size_of_val(&policy_bits),
        ))?;
        if policy_bits & 1 == 0 {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        if ResumeThread(thread.as_raw_handle()) == u32::MAX {
            return Err(io::Error::last_os_error());
        }
        Ok(child)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "run as child of job_lifetime"]
    fn waiting_worker() {
        use std::io::Read;
        let mut marker = [0; 1];
        let _ = std::io::stdin().read_exact(&mut marker);
    }
    #[test]
    fn job_lifetime() {
        let mut p = launch(
            &std::env::current_exe().unwrap(),
            "--ignored --exact tests::waiting_worker",
        )
        .unwrap();
        assert_eq!(p.wait(Duration::from_millis(150)).unwrap(), None);
        drop(p.job.take());
        assert!(p.wait(Duration::from_secs(3)).unwrap().is_some());
    }
}
