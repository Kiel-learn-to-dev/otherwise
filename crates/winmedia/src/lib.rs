//! Narrow Windows Media Foundation, D3D11, and WASAPI FFI probes with RAII lifetimes.
use std::{
    ffi::c_void,
    mem::transmute,
    ptr::{null, null_mut},
    sync::OnceLock,
};
use windows_sys::{
    Win32::{
        Foundation::{FreeLibrary, HMODULE, S_FALSE, S_OK},
        System::{
            Com::{CLSCTX_ALL, COINIT_MULTITHREADED},
            LibraryLoader::{GetProcAddress, LoadLibraryW},
        },
    },
    core::{GUID, HRESULT},
};

const MF_VERSION: u32 = 0x0002_0070;
const MFSTARTUP_LITE: u32 = 0x1;
const D3D11_SDK_VERSION: u32 = 7;
const D3D_DRIVER_TYPE_HARDWARE: i32 = 1;
const D3D_DRIVER_TYPE_WARP: i32 = 5;
const D3D11_CREATE_DEVICE_BGRA_SUPPORT: u32 = 0x20;
const D3D11_CREATE_DEVICE_VIDEO_SUPPORT: u32 = 0x800;

const E_RENDER: u32 = 0;
const E_CONSOLE: u32 = 0;
const E_NOTFOUND_HR: i32 = 0x8007_0490_u32 as i32;
const AUDCLNT_E_DEVICE_INVALIDATED_HR: i32 = 0x8889_0004_u32 as i32;

const CLSID_MM_DEVICE_ENUMERATOR: GUID = GUID::from_u128(0xBCDE0395_E52F_467C_8E3D_C4579291692E);
const IID_IMM_DEVICE_ENUMERATOR: GUID = GUID::from_u128(0xA95664D2_9614_4F35_A746_DE8DB63617E6);
const IID_IAUDIO_CLIENT: GUID = GUID::from_u128(0x1CB9AD4C_DBFA_4C32_B178_C2F568A703B2);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaBackendError {
    Unavailable,
    NoAudioDevice,
    DeviceRemoved(i32),
    Failed(i32),
}

#[repr(C)]
struct ComObject {
    vtbl: *const *const c_void,
}

struct ComPtr(*mut ComObject);

impl ComPtr {
    unsafe fn release_raw(ptr: *mut ComObject) {
        if !ptr.is_null() {
            // SAFETY: COM vtable slot 2 is `IUnknown::Release(This) -> u32`.
            unsafe {
                let vtbl = (*ptr).vtbl;
                let release: unsafe extern "system" fn(*mut ComObject) -> u32 =
                    transmute(*vtbl.add(2));
                release(ptr);
            }
        }
    }

    unsafe fn vtable_fn<T: Copy>(&self, slot: usize) -> T {
        const { assert!(size_of::<T>() == size_of::<usize>()) };
        // SAFETY: `self.0` is a valid non-null COM interface pointer and caller matches slot `T`.
        unsafe {
            let entry = *(*self.0).vtbl.add(slot);
            transmute::<&*const c_void, &T>(&entry).to_owned()
        }
    }
}

impl Drop for ComPtr {
    fn drop(&mut self) {
        // SAFETY: `self.0` is uniquely owned by this RAII wrapper.
        unsafe {
            Self::release_raw(self.0);
        }
    }
}

unsafe fn proc_addr<T: Copy>(module: HMODULE, name: &[u8]) -> Option<T> {
    const { assert!(size_of::<T>() == size_of::<usize>()) };
    // SAFETY: `module` is a valid loaded DLL handle and `name` is NUL-terminated ASCII.
    let ptr = unsafe { GetProcAddress(module, name.as_ptr()) }?;
    // SAFETY: caller matches `T` to the exact Windows DLL C ABI signature.
    Some(unsafe { transmute::<&unsafe extern "system" fn() -> isize, &T>(&ptr) }.to_owned())
}

struct Dll(HMODULE);
impl Drop for Dll {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: `self.0` was returned by `LoadLibraryW` and is owned uniquely.
            unsafe {
                FreeLibrary(self.0);
            }
        }
    }
}

type FnMfStartup = unsafe extern "system" fn(u32, u32) -> HRESULT;
type FnMfShutdown = unsafe extern "system" fn() -> HRESULT;

struct MfApi {
    _dll: Dll,
    startup: FnMfStartup,
    shutdown: FnMfShutdown,
}
// SAFETY: `mfplat.dll` stays loaded in `OnceLock` and its startup/shutdown functions are thread-safe.
unsafe impl Send for MfApi {}
// SAFETY: `mfplat.dll` functions may be called concurrently across threads.
unsafe impl Sync for MfApi {}

fn load_mf() -> Option<&'static MfApi> {
    static MF: OnceLock<Option<MfApi>> = OnceLock::new();
    MF.get_or_init(|| {
        let name = wide("mfplat.dll");
        // SAFETY: `name` is NUL-terminated UTF-16.
        let module = unsafe { LoadLibraryW(name.as_ptr()) };
        if module.is_null() {
            return None;
        }
        // SAFETY: symbol names and signatures match `mfapi.h`.
        unsafe {
            let startup = proc_addr(module, b"MFStartup\0")?;
            let shutdown = proc_addr(module, b"MFShutdown\0")?;
            Some(MfApi {
                _dll: Dll(module),
                startup,
                shutdown,
            })
        }
    })
    .as_ref()
}

pub struct MediaFoundationGuard {
    api: &'static MfApi,
}

impl MediaFoundationGuard {
    pub fn startup() -> Result<Self, MediaBackendError> {
        let api = load_mf().ok_or(MediaBackendError::Unavailable)?;
        // SAFETY: `MF_VERSION` and `MFSTARTUP_LITE` are valid constants per `mfapi.h`.
        let hr = unsafe { (api.startup)(MF_VERSION, MFSTARTUP_LITE) };
        if hr < 0 {
            return Err(MediaBackendError::Failed(hr));
        }
        Ok(Self { api })
    }
}

impl Drop for MediaFoundationGuard {
    fn drop(&mut self) {
        // SAFETY: balances the successful `MFStartup` performed when constructing `Self`.
        unsafe {
            let _ = (self.api.shutdown)();
        }
    }
}

type FnD3d11CreateDevice = unsafe extern "system" fn(
    *mut c_void,
    i32,
    HMODULE,
    u32,
    *const u32,
    u32,
    u32,
    *mut *mut ComObject,
    *mut u32,
    *mut *mut ComObject,
) -> HRESULT;

struct D3d11Api {
    _dll: Dll,
    create_device: FnD3d11CreateDevice,
}
// SAFETY: `d3d11.dll` remains loaded for process lifetime via `OnceLock`.
unsafe impl Send for D3d11Api {}
// SAFETY: `D3D11CreateDevice` is safe to invoke from worker threads.
unsafe impl Sync for D3d11Api {}

fn load_d3d11() -> Option<&'static D3d11Api> {
    static D3D: OnceLock<Option<D3d11Api>> = OnceLock::new();
    D3D.get_or_init(|| {
        let name = wide("d3d11.dll");
        // SAFETY: `name` is NUL-terminated UTF-16.
        let module = unsafe { LoadLibraryW(name.as_ptr()) };
        if module.is_null() {
            return None;
        }
        // SAFETY: signature matches `D3D11CreateDevice` in `d3d11.h`.
        let create_device = unsafe { proc_addr(module, b"D3D11CreateDevice\0")? };
        Some(D3d11Api {
            _dll: Dll(module),
            create_device,
        })
    })
    .as_ref()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct D3d11Info {
    pub hardware: bool,
    pub feature_level: u32,
    pub device_removed_reason: i32,
}

pub struct D3d11Probe;

impl D3d11Probe {
    pub fn create() -> Result<D3d11Info, MediaBackendError> {
        let api = load_d3d11().ok_or(MediaBackendError::Unavailable)?;
        for (driver_type, hardware) in [
            (D3D_DRIVER_TYPE_HARDWARE, true),
            (D3D_DRIVER_TYPE_WARP, false),
        ] {
            for flags in [
                D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            ] {
                let mut dev: *mut ComObject = null_mut();
                let mut ctx: *mut ComObject = null_mut();
                let mut level = 0u32;
                // SAFETY: output pointers are stack locals initialized on S_OK and wrapped in `ComPtr`.
                let hr = unsafe {
                    (api.create_device)(
                        null_mut(),
                        driver_type,
                        null_mut(),
                        flags,
                        null(),
                        0,
                        D3D11_SDK_VERSION,
                        &mut dev,
                        &mut level,
                        &mut ctx,
                    )
                };
                let _ctx = ComPtr(ctx);
                if hr < 0 || dev.is_null() {
                    let _dev = ComPtr(dev);
                    continue;
                }
                let device = ComPtr(dev);
                // SAFETY: `ID3D11Device::GetDeviceRemovedReason` is vtable slot 39 per `d3d11.h`.
                let reason = unsafe {
                    let f: unsafe extern "system" fn(*mut ComObject) -> HRESULT =
                        device.vtable_fn(39);
                    f(device.0)
                };
                if reason < 0 {
                    return Err(MediaBackendError::DeviceRemoved(reason));
                }
                return Ok(D3d11Info {
                    hardware,
                    feature_level: level,
                    device_removed_reason: reason,
                });
            }
        }
        Err(MediaBackendError::Unavailable)
    }
}

type FnCoInitEx = unsafe extern "system" fn(*const c_void, u32) -> HRESULT;
type FnCoUninit = unsafe extern "system" fn();
type FnCoCreateInstance = unsafe extern "system" fn(
    *const GUID,
    *mut c_void,
    u32,
    *const GUID,
    *mut *mut ComObject,
) -> HRESULT;
type FnCoTaskMemFree = unsafe extern "system" fn(*const c_void);

struct Ole32Api {
    _dll: Dll,
    co_init: FnCoInitEx,
    co_uninit: FnCoUninit,
    co_create: FnCoCreateInstance,
    co_free: FnCoTaskMemFree,
}
// SAFETY: `ole32.dll` stays loaded for process lifetime via `OnceLock`.
unsafe impl Send for Ole32Api {}
// SAFETY: `ole32.dll` functions are thread-safe when each thread balances its own COM apartment.
unsafe impl Sync for Ole32Api {}

fn load_ole32() -> Option<&'static Ole32Api> {
    static OLE: OnceLock<Option<Ole32Api>> = OnceLock::new();
    OLE.get_or_init(|| {
        let name = wide("ole32.dll");
        // SAFETY: `name` is NUL-terminated UTF-16.
        let module = unsafe { LoadLibraryW(name.as_ptr()) };
        if module.is_null() {
            return None;
        }
        // SAFETY: symbol names and signatures match `combaseapi.h`.
        unsafe {
            Some(Ole32Api {
                co_init: proc_addr(module, b"CoInitializeEx\0")?,
                co_uninit: proc_addr(module, b"CoUninitialize\0")?,
                co_create: proc_addr(module, b"CoCreateInstance\0")?,
                co_free: proc_addr(module, b"CoTaskMemFree\0")?,
                _dll: Dll(module),
            })
        }
    })
    .as_ref()
}

struct ComApartment {
    api: &'static Ole32Api,
    should_uninit: bool,
}
impl Drop for ComApartment {
    fn drop(&mut self) {
        if self.should_uninit {
            // SAFETY: balances the thread-local `CoInitializeEx` call on the same thread.
            unsafe { (self.api.co_uninit)() };
        }
    }
}

#[repr(C)]
struct WaveFormatEx {
    format_tag: u16,
    channels: u16,
    samples_per_sec: u32,
    avg_bytes_per_sec: u32,
    block_align: u16,
    bits_per_sample: u16,
    cb_size: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioFormat {
    pub channels: u16,
    pub sample_rate: u32,
    pub bits_per_sample: u16,
}

pub struct WasapiProbe;

impl WasapiProbe {
    pub fn default_render_format() -> Result<AudioFormat, MediaBackendError> {
        std::thread::Builder::new()
            .name("wasapi-probe".into())
            .spawn(probe_wasapi_on_thread)
            .map_err(|_| MediaBackendError::Unavailable)?
            .join()
            .map_err(|_| MediaBackendError::Unavailable)?
    }
}

fn probe_wasapi_on_thread() -> Result<AudioFormat, MediaBackendError> {
    let ole = load_ole32().ok_or(MediaBackendError::Unavailable)?;
    // SAFETY: runs on a dedicated worker thread with no prior COM apartment.
    let hr = unsafe { (ole.co_init)(null(), COINIT_MULTITHREADED as u32) };
    let _apt = if hr == S_OK || hr == S_FALSE {
        Some(ComApartment {
            api: ole,
            should_uninit: true,
        })
    } else if (hr as u32) == 0x8001_0106 {
        // RPC_E_CHANGED_MODE: thread already initialized in another apartment.
        None
    } else {
        return Err(MediaBackendError::Failed(hr));
    };

    let mut enum_ptr: *mut ComObject = null_mut();
    // SAFETY: `CLSID_MM_DEVICE_ENUMERATOR` and `IID_IMM_DEVICE_ENUMERATOR` are valid GUIDs.
    let hr = unsafe {
        (ole.co_create)(
            &CLSID_MM_DEVICE_ENUMERATOR,
            null_mut(),
            CLSCTX_ALL,
            &IID_IMM_DEVICE_ENUMERATOR,
            &mut enum_ptr,
        )
    };
    let enumerator = ComPtr(enum_ptr);
    if hr < 0 || enumerator.0.is_null() {
        return Err(MediaBackendError::Failed(hr));
    }

    let mut device_ptr: *mut ComObject = null_mut();
    // SAFETY: `IMMDeviceEnumerator::GetDefaultAudioEndpoint` is vtable slot 4 per `mmdeviceapi.h`.
    let hr = unsafe {
        let f: unsafe extern "system" fn(*mut ComObject, u32, u32, *mut *mut ComObject) -> HRESULT =
            enumerator.vtable_fn(4);
        f(enumerator.0, E_RENDER, E_CONSOLE, &mut device_ptr)
    };
    let device = ComPtr(device_ptr);
    if hr == E_NOTFOUND_HR || hr == AUDCLNT_E_DEVICE_INVALIDATED_HR {
        return Err(MediaBackendError::NoAudioDevice);
    }
    if hr < 0 || device.0.is_null() {
        return Err(MediaBackendError::Failed(hr));
    }

    let mut client_ptr: *mut ComObject = null_mut();
    // SAFETY: `IMMDevice::Activate` is vtable slot 3 per `mmdeviceapi.h`.
    let hr = unsafe {
        let f: unsafe extern "system" fn(
            *mut ComObject,
            *const GUID,
            u32,
            *mut c_void,
            *mut *mut ComObject,
        ) -> HRESULT = device.vtable_fn(3);
        f(
            device.0,
            &IID_IAUDIO_CLIENT,
            CLSCTX_ALL,
            null_mut(),
            &mut client_ptr,
        )
    };
    let client = ComPtr(client_ptr);
    if hr == AUDCLNT_E_DEVICE_INVALIDATED_HR {
        return Err(MediaBackendError::NoAudioDevice);
    }
    if hr < 0 || client.0.is_null() {
        return Err(MediaBackendError::Failed(hr));
    }

    let mut fmt_ptr: *mut WaveFormatEx = null_mut();
    // SAFETY: `IAudioClient::GetMixFormat` is vtable slot 8 per `audioclient.h`.
    let hr = unsafe {
        let f: unsafe extern "system" fn(*mut ComObject, *mut *mut WaveFormatEx) -> HRESULT =
            client.vtable_fn(8);
        f(client.0, &mut fmt_ptr)
    };
    if hr == AUDCLNT_E_DEVICE_INVALIDATED_HR {
        return Err(MediaBackendError::NoAudioDevice);
    }
    if hr < 0 || fmt_ptr.is_null() {
        return Err(MediaBackendError::Failed(hr));
    }
    // SAFETY: `fmt_ptr` was allocated by COM task allocator on S_OK and is freed via `CoTaskMemFree`.
    let out = unsafe {
        let fmt = &*fmt_ptr;
        let res = AudioFormat {
            channels: fmt.channels,
            sample_rate: fmt.samples_per_sec,
            bits_per_sample: fmt.bits_per_sample,
        };
        (ole.co_free)(fmt_ptr.cast());
        res
    };
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mf_d3d11_and_wasapi_probes() {
        let _mf = MediaFoundationGuard::startup().unwrap();
        let d3d = D3d11Probe::create().unwrap();
        assert!(d3d.feature_level > 0);
        assert_eq!(d3d.device_removed_reason, S_OK);
        match WasapiProbe::default_render_format() {
            Ok(fmt) => {
                assert!(fmt.channels > 0);
                assert!(fmt.sample_rate > 0);
            }
            Err(MediaBackendError::NoAudioDevice) => {}
            Err(other) => panic!("unexpected WASAPI error: {other:?}"),
        }
    }
}
