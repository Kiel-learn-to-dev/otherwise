use super::*;
use std::os::windows::{ffi::OsStrExt, fs::MetadataExt};
use windows_sys::Win32::{
    Security::{Authorization::*, *},
    Storage::FileSystem::*,
};

fn wide(path: &Path) -> io::Result<Vec<u16>> {
    let mut v = path.as_os_str().encode_wide().collect::<Vec<_>>();
    if v.contains(&0) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    v.push(0);
    Ok(v)
}
const ACL_TEXT: &str = "D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;OW)";
fn check(path: &Path, dir: bool) -> io::Result<()> {
    let path = wide(path)?;
    let mut descriptor = null_mut();
    // SAFETY: the terminated path lives through the call, which allocates
    // the returned descriptor and retains no references to local variables.
    let error = unsafe {
        GetNamedSecurityInfoW(
            path.as_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
            &mut descriptor,
        )
    };
    if error != 0 {
        return Err(io::Error::from_raw_os_error(error as i32));
    }
    let _descriptor = Local(descriptor);
    let mut text = null_mut();
    let mut len = 0;
    // SAFETY: Windows returned a valid descriptor above. Output is a new
    // LocalAlloc string with a length expressed in UTF-16 code units.
    if unsafe {
        ConvertSecurityDescriptorToStringSecurityDescriptorW(
            descriptor,
            1,
            DACL_SECURITY_INFORMATION,
            &mut text,
            &mut len,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    let _text = Local(text.cast());
    if text.is_null() || len > 4096 {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    // SAFETY: the output string remains live via _text, on this thread only.
    let s = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(text, len as usize) });
    let s = s.trim_end_matches('\0');
    let valid = if dir {
        s == ACL_TEXT
    } else {
        matches!(
            s,
            "D:AI(A;ID;FA;;;SY)(A;ID;FA;;;OW)" | "D:(A;ID;FA;;;SY)(A;ID;FA;;;OW)"
        )
    };
    if !valid {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(())
}
pub(super) fn plain(path: &Path) -> io::Result<()> {
    match path.symlink_metadata() {
        Ok(m) if m.is_file() && m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0 => {
            check(path, false)
        }
        Ok(_) => Err(io::ErrorKind::PermissionDenied.into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}
pub(super) fn create(path: &Path) -> io::Result<()> {
    let name = wide(path)?;
    let s: Vec<_> = ACL_TEXT.encode_utf16().chain([0]).collect();
    let mut descriptor = null_mut();
    // SAFETY: s is terminated, and the descriptor has a single owner below.
    if unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            s.as_ptr(),
            1,
            &mut descriptor,
            null_mut(),
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    let _memory = Local(descriptor);
    let attrs = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor,
        bInheritHandle: 0,
    };
    // SAFETY: name and the self-contained descriptor remain live until this
    // synchronous call completes. The API retains neither pointer.
    if unsafe { CreateDirectoryW(name.as_ptr(), &attrs) } == 0 {
        let error = io::Error::last_os_error();
        if error.kind() != io::ErrorKind::AlreadyExists {
            return Err(error);
        }
    }
    let m = path.symlink_metadata()?;
    if !m.is_dir() || m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    check(path, true)
}
