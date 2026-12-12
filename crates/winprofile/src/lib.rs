use std::{
    fs::{File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};
use zeroize::{Zeroize, Zeroizing};
mod directory;
const LIMIT: usize = 16 * 1024 * 1024;
struct Local(*mut std::ffi::c_void);
impl Drop for Local {
    fn drop(&mut self) {
        // SAFETY: this unique guard owns a Windows LocalAlloc result.
        unsafe {
            LocalFree(self.0);
        }
    }
}
fn protect(data: &[u8], encrypt: bool) -> io::Result<Zeroizing<Vec<u8>>> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: data
            .len()
            .try_into()
            .map_err(|_| io::ErrorKind::InvalidInput)?,
        pbData: data.as_ptr().cast_mut(),
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    // SAFETY: DPAPI reads the live input synchronously, initializes out on
    // success, does not retain pointers and has no UI or thread affinity here.
    let ok = unsafe {
        if encrypt {
            CryptProtectData(
                &input,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        } else {
            CryptUnprotectData(
                &input,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        }
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    let _memory = Local(out.pbData.cast());
    if out.pbData.is_null() || out.cbData as usize > LIMIT + 65536 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    // SAFETY: successful DPAPI output owns exactly cbData bytes, exclusively
    // borrowed until the guard above releases them on this thread.
    let bytes = unsafe { std::slice::from_raw_parts_mut(out.pbData, out.cbData as usize) };
    let copy = Zeroizing::new(bytes.to_vec());
    bytes.zeroize();
    Ok(copy)
}

pub struct Profile {
    dir: PathBuf,
    _lock: File,
}
impl Profile {
    pub fn open(parent: &Path) -> io::Result<Self> {
        let dir = parent.join("Profile-v1");
        directory::create(&dir)?;
        let path = dir.join("session.lock");
        directory::plain(&path)?;
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        lock.try_lock()?;
        Ok(Self { dir, _lock: lock })
    }
    pub fn read(&self) -> io::Result<Option<Zeroizing<Vec<u8>>>> {
        let path = self.dir.join("state.bin");
        directory::plain(&path)?;
        let file = match File::open(path) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        };
        let mut data = Vec::new();
        file.take((LIMIT + 65537) as u64).read_to_end(&mut data)?;
        if data.len() > LIMIT + 65536 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let clear = protect(&data, false)?;
        if clear.len() > LIMIT {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(Some(clear))
    }
    pub fn save(&self, data: &[u8]) -> io::Result<()> {
        if data.len() > LIMIT || data.is_empty() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let bytes = protect(data, true)?;
        let path = self.dir.join("state.bin");
        directory::plain(&path)?;
        let mut temp = tempfile::NamedTempFile::new_in(&self.dir)?;
        temp.write_all(&bytes)?;
        temp.as_file().sync_all()?;
        temp.persist(path).map_err(|e| e.error)?;
        Ok(())
    }
}
#[test]
fn protected_replace() {
    let dir = tempfile::tempdir().unwrap();
    let profile = Profile::open(dir.path()).unwrap();
    assert!(Profile::open(dir.path()).is_err());
    assert!(profile.read().unwrap().is_none());
    profile.save(b"fixture one").unwrap();
    profile.save(b"fixture two").unwrap();
    drop(profile);
    let profile = Profile::open(dir.path()).unwrap();
    assert_eq!(profile.read().unwrap().unwrap().as_slice(), b"fixture two");
    let path = dir.path().join("Profile-v1/state.bin");
    let bytes = std::fs::read(&path).unwrap();
    assert!(!bytes.windows(7).any(|s| s == b"fixture"));
    assert!(profile.save(&vec![0; LIMIT + 1]).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    std::fs::write(&path, &bytes[..bytes.len() / 2]).unwrap();
    assert!(profile.read().is_err());
}

#[test]
fn refuse_existing_unprotected_directory() {
    let parent = tempfile::tempdir().unwrap();
    std::fs::create_dir(parent.path().join("Profile-v1")).unwrap();
    assert!(Profile::open(parent.path()).is_err());
}
