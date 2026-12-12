//! Narrow Windows WebAuthn (`webauthn.dll`) FFI boundary.
use std::{
    ffi::c_void,
    mem::transmute,
    ptr::{null, null_mut},
    sync::OnceLock,
};
use windows_sys::{
    Win32::{
        Foundation::{FreeLibrary, HMODULE, HWND},
        System::LibraryLoader::{GetProcAddress, LoadLibraryW},
        UI::WindowsAndMessaging::{GetDesktopWindow, GetForegroundWindow},
    },
    core::{BOOL, GUID, HRESULT, PCWSTR},
};

const SHA256_WIDE: &[u16] = &[
    b'S' as u16,
    b'H' as u16,
    b'A' as u16,
    b'-' as u16,
    b'2' as u16,
    b'5' as u16,
    b'6' as u16,
    0,
];
const PUBLIC_KEY_WIDE: &[u16] = &[
    b'p' as u16,
    b'u' as u16,
    b'b' as u16,
    b'l' as u16,
    b'i' as u16,
    b'c' as u16,
    b'-' as u16,
    b'k' as u16,
    b'e' as u16,
    b'y' as u16,
    0,
];
const DLL_WIDE: &[u16] = &[
    b'w' as u16,
    b'e' as u16,
    b'b' as u16,
    b'a' as u16,
    b'u' as u16,
    b't' as u16,
    b'h' as u16,
    b'n' as u16,
    b'.' as u16,
    b'd' as u16,
    b'l' as u16,
    b'l' as u16,
    0,
];

const ERROR_CANCELLED_HR: i32 = 0x8007_04C7_u32 as i32;
const NTE_USER_CANCELLED_HR: i32 = 0x8009_0036_u32 as i32;
const NTE_NOT_SUPPORTED_HR: i32 = 0x8009_0029_u32 as i32;

const ATTACHMENT_ANY: u32 = 0;
const ATTACHMENT_PLATFORM: u32 = 1;
const ATTACHMENT_CROSS_PLATFORM: u32 = 2;

const UV_ANY: u32 = 0;
const UV_REQUIRED: u32 = 1;
const UV_PREFERRED: u32 = 2;
const UV_DISCOURAGED: u32 = 3;

const ATTESTATION_NONE: u32 = 1;
const ATTESTATION_INDIRECT: u32 = 2;
const ATTESTATION_DIRECT: u32 = 3;

#[repr(C)]
struct RpEntityInfo {
    version: u32,
    id: PCWSTR,
    name: PCWSTR,
    icon: PCWSTR,
}

#[repr(C)]
struct UserEntityInfo {
    version: u32,
    cb_id: u32,
    pb_id: *mut u8,
    name: PCWSTR,
    icon: PCWSTR,
    display_name: PCWSTR,
}

#[repr(C)]
struct ClientData {
    version: u32,
    cb_client_data_json: u32,
    pb_client_data_json: *mut u8,
    hash_alg_id: PCWSTR,
}

#[repr(C)]
struct CoseCredParam {
    version: u32,
    credential_type: PCWSTR,
    alg: i32,
}

#[repr(C)]
struct CoseCredParams {
    count: u32,
    items: *mut CoseCredParam,
}

#[repr(C)]
struct Credential {
    version: u32,
    cb_id: u32,
    pb_id: *mut u8,
    credential_type: PCWSTR,
}

#[repr(C)]
struct Credentials {
    count: u32,
    items: *mut Credential,
}

#[repr(C)]
struct Extension {
    id: PCWSTR,
    cb: u32,
    pv: *mut c_void,
}

#[repr(C)]
struct Extensions {
    count: u32,
    items: *mut Extension,
}

#[repr(C)]
struct MakeCredentialOptions {
    version: u32,
    timeout_ms: u32,
    credential_list: Credentials,
    extensions: Extensions,
    authenticator_attachment: u32,
    require_resident_key: BOOL,
    user_verification: u32,
    attestation_preference: u32,
    flags: u32,
    cancellation_id: *mut GUID,
}

#[repr(C)]
struct GetAssertionOptions {
    version: u32,
    timeout_ms: u32,
    credential_list: Credentials,
    extensions: Extensions,
    authenticator_attachment: u32,
    user_verification: u32,
    flags: u32,
    u2f_app_id: PCWSTR,
    pb_u2f_app_id: *mut BOOL,
    cancellation_id: *mut GUID,
}

#[repr(C)]
struct CredentialAttestation {
    version: u32,
    format_type: PCWSTR,
    cb_auth_data: u32,
    pb_auth_data: *mut u8,
    cb_attestation: u32,
    pb_attestation: *mut u8,
    decode_type: u32,
    pv_decode: *mut c_void,
    cb_attestation_object: u32,
    pb_attestation_object: *mut u8,
    cb_credential_id: u32,
    pb_credential_id: *mut u8,
    extensions: Extensions,
    used_transport: u32,
}

#[repr(C)]
struct Assertion {
    version: u32,
    cb_auth_data: u32,
    pb_auth_data: *mut u8,
    cb_signature: u32,
    pb_signature: *mut u8,
    credential: Credential,
    cb_user_id: u32,
    pb_user_id: *mut u8,
    extensions: Extensions,
    cb_large_blob: u32,
    pb_large_blob: *mut u8,
    large_blob_status: u32,
    hmac_secret: *mut c_void,
    used_transport: u32,
}

type FnGetApiVersion = unsafe extern "system" fn() -> u32;
type FnIsUvAvailable = unsafe extern "system" fn(*mut BOOL) -> HRESULT;
type FnGetCancelId = unsafe extern "system" fn(*mut GUID) -> HRESULT;
type FnCancelOp = unsafe extern "system" fn(*const GUID) -> HRESULT;
type FnMakeCredential = unsafe extern "system" fn(
    HWND,
    *const RpEntityInfo,
    *const UserEntityInfo,
    *const CoseCredParams,
    *const ClientData,
    *const MakeCredentialOptions,
    *mut *mut CredentialAttestation,
) -> HRESULT;
type FnGetAssertion = unsafe extern "system" fn(
    HWND,
    PCWSTR,
    *const ClientData,
    *const GetAssertionOptions,
    *mut *mut Assertion,
) -> HRESULT;
type FnFreeAttestation = unsafe extern "system" fn(*mut CredentialAttestation);
type FnFreeAssertion = unsafe extern "system" fn(*mut Assertion);

struct Api {
    _module: HMODULE,
    version: u32,
    is_uv_available: FnIsUvAvailable,
    get_cancel_id: FnGetCancelId,
    cancel_op: FnCancelOp,
    make_credential: FnMakeCredential,
    get_assertion: FnGetAssertion,
    free_attestation: FnFreeAttestation,
    free_assertion: FnFreeAssertion,
}

// SAFETY: loaded DLL function pointers in Windows system `webauthn.dll` remain valid and
// thread-safe for the process lifetime because `_module` is kept loaded in a `OnceLock`.
unsafe impl Send for Api {}
// SAFETY: all exported `WebAuthN*` entry points are safe to invoke concurrently across threads.
unsafe impl Sync for Api {}

impl Drop for Api {
    fn drop(&mut self) {
        if !self._module.is_null() {
            // SAFETY: `_module` was returned by `LoadLibraryW` and is owned uniquely by `Api`.
            unsafe {
                FreeLibrary(self._module);
            }
        }
    }
}

unsafe fn proc_addr<T: Copy>(module: HMODULE, name: &[u8]) -> Option<T> {
    // SAFETY: `module` is a valid HMODULE from `LoadLibraryW` and `name` is NUL-terminated ASCII.
    let ptr = unsafe { GetProcAddress(module, name.as_ptr()) }?;
    // SAFETY: caller ensures `T` matches the exact `webauthn.h` C ABI function signature.
    Some(unsafe { transmute_copy_fn(ptr) })
}

#[inline]
unsafe fn transmute_copy_fn<T: Copy>(f: unsafe extern "system" fn() -> isize) -> T {
    const { assert!(size_of::<T>() == size_of::<usize>()) };
    // SAFETY: `f` and `T` are both non-null `extern "system"` function pointers of pointer size.
    unsafe { transmute::<&unsafe extern "system" fn() -> isize, &T>(&f) }.to_owned()
}

fn load_api() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(|| {
        // SAFETY: `DLL_WIDE` is NUL-terminated static UTF-16 `"webauthn.dll"`.
        let module = unsafe { LoadLibraryW(DLL_WIDE.as_ptr()) };
        if module.is_null() {
            return None;
        }
        // SAFETY: each symbol name is NUL-terminated and matched to its `webauthn.h` signature.
        unsafe {
            let get_ver: FnGetApiVersion = proc_addr(module, b"WebAuthNGetApiVersionNumber\0")?;
            let is_uv_available = proc_addr(
                module,
                b"WebAuthNIsUserVerifyingPlatformAuthenticatorAvailable\0",
            )?;
            let get_cancel_id = proc_addr(module, b"WebAuthNGetCancellationId\0")?;
            let cancel_op = proc_addr(module, b"WebAuthNCancelCurrentOperation\0")?;
            let make_credential = proc_addr(module, b"WebAuthNAuthenticatorMakeCredential\0")?;
            let get_assertion = proc_addr(module, b"WebAuthNAuthenticatorGetAssertion\0")?;
            let free_attestation = proc_addr(module, b"WebAuthNFreeCredentialAttestation\0")?;
            let free_assertion = proc_addr(module, b"WebAuthNFreeAssertion\0")?;
            let version = get_ver();
            Some(Api {
                _module: module,
                version,
                is_uv_available,
                get_cancel_id,
                cancel_op,
                make_credential,
                get_assertion,
                free_attestation,
                free_assertion,
            })
        }
    })
    .as_ref()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Unavailable,
    Cancelled,
    NotAllowed,
    NotSupported,
    Failed(i32),
}

fn map_hr(hr: HRESULT) -> Error {
    match hr {
        ERROR_CANCELLED_HR | NTE_USER_CANCELLED_HR => Error::Cancelled,
        NTE_NOT_SUPPORTED_HR => Error::NotSupported,
        other if (other as u32) == 0x8009_0011 || (other as u32) == 0x8007_05B4 => {
            Error::NotAllowed
        }
        other => Error::Failed(other),
    }
}

pub fn api_version() -> Option<u32> {
    load_api().map(|api| api.version)
}

pub fn is_platform_authenticator_available() -> Result<bool, Error> {
    let api = load_api().ok_or(Error::Unavailable)?;
    let mut available: BOOL = 0;
    // SAFETY: `available` is a valid stack `BOOL` out-pointer for the duration of the call.
    let hr = unsafe { (api.is_uv_available)(&mut available) };
    if hr < 0 {
        return Err(map_hr(hr));
    }
    Ok(available != 0)
}

#[derive(Clone, Copy)]
pub struct CancellationToken {
    guid: GUID,
}

impl CancellationToken {
    pub fn new() -> Result<Self, Error> {
        let api = load_api().ok_or(Error::Unavailable)?;
        let mut guid = GUID::from_u128(0);
        // SAFETY: `guid` is a valid stack `GUID` out-pointer initialized on success.
        let hr = unsafe { (api.get_cancel_id)(&mut guid) };
        if hr < 0 {
            return Err(map_hr(hr));
        }
        Ok(Self { guid })
    }

    pub fn cancel(&self) -> Result<(), Error> {
        let api = load_api().ok_or(Error::Unavailable)?;
        // SAFETY: `self.guid` is a valid `GUID` initialized by `WebAuthNGetCancellationId`.
        let hr = unsafe { (api.cancel_op)(&self.guid) };
        if hr < 0 {
            return Err(map_hr(hr));
        }
        Ok(())
    }
}

pub struct CreateRequest<'a> {
    pub hwnd: Option<isize>,
    pub rp_id: &'a str,
    pub rp_name: &'a str,
    pub user_id: &'a [u8],
    pub user_name: &'a str,
    pub user_display_name: &'a str,
    pub client_data_json: &'a [u8],
    pub algs: &'a [i32],
    pub timeout_ms: u32,
    pub exclude_ids: &'a [&'a [u8]],
    pub resident_key: bool,
    pub user_verification: Option<&'a str>,
    pub authenticator_attachment: Option<&'a str>,
    pub attestation: &'a str,
    pub cancel: Option<CancellationToken>,
}

pub struct CreateResponse {
    pub credential_id: Vec<u8>,
    pub attestation_object: Vec<u8>,
    pub transport_bits: u32,
}

pub struct GetRequest<'a> {
    pub hwnd: Option<isize>,
    pub rp_id: &'a str,
    pub client_data_json: &'a [u8],
    pub timeout_ms: u32,
    pub allow_ids: &'a [&'a [u8]],
    pub user_verification: Option<&'a str>,
    pub cancel: Option<CancellationToken>,
}

pub struct GetResponse {
    pub credential_id: Vec<u8>,
    pub authenticator_data: Vec<u8>,
    pub signature: Vec<u8>,
    pub user_handle: Option<Vec<u8>>,
    pub transport_bits: u32,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn resolve_hwnd(hwnd: Option<isize>) -> HWND {
    if let Some(raw) = hwnd.filter(|&v| v != 0) {
        return raw as HWND;
    }
    // SAFETY: `GetForegroundWindow` and `GetDesktopWindow` take no pointers and return an HWND or null.
    unsafe {
        let fg = GetForegroundWindow();
        if !fg.is_null() {
            fg
        } else {
            GetDesktopWindow()
        }
    }
}

fn map_uv(uv: Option<&str>) -> u32 {
    match uv {
        Some("required") => UV_REQUIRED,
        Some("preferred") => UV_PREFERRED,
        Some("discouraged") => UV_DISCOURAGED,
        _ => UV_ANY,
    }
}

fn map_attachment(att: Option<&str>) -> u32 {
    match att {
        Some("platform") => ATTACHMENT_PLATFORM,
        Some("cross-platform") => ATTACHMENT_CROSS_PLATFORM,
        _ => ATTACHMENT_ANY,
    }
}

fn map_attestation(att: &str) -> u32 {
    match att {
        "indirect" => ATTESTATION_INDIRECT,
        "direct" => ATTESTATION_DIRECT,
        _ => ATTESTATION_NONE,
    }
}

struct AttestationGuard {
    api: &'static Api,
    ptr: *mut CredentialAttestation,
}
impl Drop for AttestationGuard {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            // SAFETY: `self.ptr` was allocated by `WebAuthNAuthenticatorMakeCredential`.
            unsafe { (self.api.free_attestation)(self.ptr) };
        }
    }
}

struct AssertionGuard {
    api: &'static Api,
    ptr: *mut Assertion,
}
impl Drop for AssertionGuard {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            // SAFETY: `self.ptr` was allocated by `WebAuthNAuthenticatorGetAssertion`.
            unsafe { (self.api.free_assertion)(self.ptr) };
        }
    }
}

unsafe fn copy_bytes(ptr: *const u8, len: u32) -> Result<Vec<u8>, Error> {
    if len == 0 {
        return Ok(Vec::new());
    }
    if ptr.is_null() || len > 16 * 1024 * 1024 {
        return Err(Error::Failed(-1));
    }
    // SAFETY: caller verified `ptr` is non-null and valid for `len` bytes from Windows output.
    Ok(unsafe { std::slice::from_raw_parts(ptr, len as usize) }.to_vec())
}

pub fn make_credential(req: &CreateRequest<'_>) -> Result<CreateResponse, Error> {
    let api = load_api().ok_or(Error::Unavailable)?;
    let rp_id = wide(req.rp_id);
    let rp_name = wide(req.rp_name);
    let user_name = wide(req.user_name);
    let user_display = wide(req.user_display_name);

    let rp = RpEntityInfo {
        version: 1,
        id: rp_id.as_ptr(),
        name: rp_name.as_ptr(),
        icon: null(),
    };
    let mut user_id = req.user_id.to_vec();
    let user = UserEntityInfo {
        version: 1,
        cb_id: u32::try_from(user_id.len()).map_err(|_| Error::NotAllowed)?,
        pb_id: user_id.as_mut_ptr(),
        name: user_name.as_ptr(),
        icon: null(),
        display_name: user_display.as_ptr(),
    };

    let mut client_bytes = req.client_data_json.to_vec();
    let client_data = ClientData {
        version: 1,
        cb_client_data_json: u32::try_from(client_bytes.len()).map_err(|_| Error::NotAllowed)?,
        pb_client_data_json: client_bytes.as_mut_ptr(),
        hash_alg_id: SHA256_WIDE.as_ptr(),
    };

    let mut cose_params: Vec<CoseCredParam> = req
        .algs
        .iter()
        .map(|&alg| CoseCredParam {
            version: 1,
            credential_type: PUBLIC_KEY_WIDE.as_ptr(),
            alg,
        })
        .collect();
    let params = CoseCredParams {
        count: u32::try_from(cose_params.len()).map_err(|_| Error::NotAllowed)?,
        items: cose_params.as_mut_ptr(),
    };

    let mut exclude_bufs: Vec<Vec<u8>> = req.exclude_ids.iter().map(|id| id.to_vec()).collect();
    let mut exclude_creds: Vec<Credential> = exclude_bufs
        .iter_mut()
        .map(|buf| Credential {
            version: 1,
            cb_id: buf.len() as u32,
            pb_id: buf.as_mut_ptr(),
            credential_type: PUBLIC_KEY_WIDE.as_ptr(),
        })
        .collect();

    let mut cancel_guid = req.cancel.map(|c| c.guid);
    let opts = MakeCredentialOptions {
        version: if api.version >= 2 { 2 } else { 1 },
        timeout_ms: req.timeout_ms,
        credential_list: Credentials {
            count: exclude_creds.len() as u32,
            items: if exclude_creds.is_empty() {
                null_mut()
            } else {
                exclude_creds.as_mut_ptr()
            },
        },
        extensions: Extensions {
            count: 0,
            items: null_mut(),
        },
        authenticator_attachment: map_attachment(req.authenticator_attachment),
        require_resident_key: BOOL::from(req.resident_key),
        user_verification: map_uv(req.user_verification),
        attestation_preference: map_attestation(req.attestation),
        flags: 0,
        cancellation_id: cancel_guid.as_mut().map_or(null_mut(), |g| &raw mut *g),
    };

    let mut out_ptr: *mut CredentialAttestation = null_mut();
    let hwnd = resolve_hwnd(req.hwnd);
    // SAFETY: all input structs, UTF-16 buffers, byte slices, and `cancel_guid` stay live
    // synchronously across the blocking call; `out_ptr` is freed via `AttestationGuard`.
    let hr = unsafe {
        (api.make_credential)(hwnd, &rp, &user, &params, &client_data, &opts, &mut out_ptr)
    };
    let _guard = AttestationGuard { api, ptr: out_ptr };
    if hr < 0 {
        return Err(map_hr(hr));
    }
    if out_ptr.is_null() {
        return Err(Error::Failed(-1));
    }
    // SAFETY: `out_ptr` is non-null after `hr >= 0` and remains owned until `_guard` drops.
    let att = unsafe { &*out_ptr };
    if att.version < 1 {
        return Err(Error::Failed(-1));
    }
    // SAFETY: Windows allocated `pb_credential_id` and `pb_attestation_object` with matching byte counts.
    let credential_id = unsafe { copy_bytes(att.pb_credential_id, att.cb_credential_id)? };
    // SAFETY: Windows allocated `pb_attestation_object` for `cb_attestation_object` bytes.
    let attestation_object =
        unsafe { copy_bytes(att.pb_attestation_object, att.cb_attestation_object)? };
    let transport_bits = if att.version >= 3 {
        att.used_transport
    } else {
        0
    };
    Ok(CreateResponse {
        credential_id,
        attestation_object,
        transport_bits,
    })
}

pub fn get_assertion(req: &GetRequest<'_>) -> Result<GetResponse, Error> {
    let api = load_api().ok_or(Error::Unavailable)?;
    let rp_id = wide(req.rp_id);
    let mut client_bytes = req.client_data_json.to_vec();
    let client_data = ClientData {
        version: 1,
        cb_client_data_json: u32::try_from(client_bytes.len()).map_err(|_| Error::NotAllowed)?,
        pb_client_data_json: client_bytes.as_mut_ptr(),
        hash_alg_id: SHA256_WIDE.as_ptr(),
    };

    let mut allow_bufs: Vec<Vec<u8>> = req.allow_ids.iter().map(|id| id.to_vec()).collect();
    let mut allow_creds: Vec<Credential> = allow_bufs
        .iter_mut()
        .map(|buf| Credential {
            version: 1,
            cb_id: buf.len() as u32,
            pb_id: buf.as_mut_ptr(),
            credential_type: PUBLIC_KEY_WIDE.as_ptr(),
        })
        .collect();

    let mut cancel_guid = req.cancel.map(|c| c.guid);
    let opts = GetAssertionOptions {
        version: if api.version >= 2 { 3 } else { 1 },
        timeout_ms: req.timeout_ms,
        credential_list: Credentials {
            count: allow_creds.len() as u32,
            items: if allow_creds.is_empty() {
                null_mut()
            } else {
                allow_creds.as_mut_ptr()
            },
        },
        extensions: Extensions {
            count: 0,
            items: null_mut(),
        },
        authenticator_attachment: ATTACHMENT_ANY,
        user_verification: map_uv(req.user_verification),
        flags: 0,
        u2f_app_id: null(),
        pb_u2f_app_id: null_mut(),
        cancellation_id: cancel_guid.as_mut().map_or(null_mut(), |g| &raw mut *g),
    };

    let mut out_ptr: *mut Assertion = null_mut();
    let hwnd = resolve_hwnd(req.hwnd);
    // SAFETY: all input structs, UTF-16 strings, byte buffers, and `cancel_guid` stay live
    // synchronously across the blocking call; `out_ptr` is freed via `AssertionGuard`.
    let hr =
        unsafe { (api.get_assertion)(hwnd, rp_id.as_ptr(), &client_data, &opts, &mut out_ptr) };
    let _guard = AssertionGuard { api, ptr: out_ptr };
    if hr < 0 {
        return Err(map_hr(hr));
    }
    if out_ptr.is_null() {
        return Err(Error::Failed(-1));
    }
    // SAFETY: `out_ptr` is non-null after `hr >= 0` and remains owned until `_guard` drops.
    let assertion = unsafe { &*out_ptr };
    if assertion.version < 1 {
        return Err(Error::Failed(-1));
    }
    // SAFETY: Windows allocated the assertion buffers for their reported byte lengths.
    let credential_id =
        unsafe { copy_bytes(assertion.credential.pb_id, assertion.credential.cb_id)? };
    // SAFETY: Windows allocated `pb_auth_data` for `cb_auth_data` bytes.
    let authenticator_data = unsafe { copy_bytes(assertion.pb_auth_data, assertion.cb_auth_data)? };
    // SAFETY: Windows allocated `pb_signature` for `cb_signature` bytes.
    let signature = unsafe { copy_bytes(assertion.pb_signature, assertion.cb_signature)? };
    let user_handle = if assertion.cb_user_id > 0 && !assertion.pb_user_id.is_null() {
        // SAFETY: `pb_user_id` is non-null and valid for `cb_user_id` bytes.
        Some(unsafe { copy_bytes(assertion.pb_user_id, assertion.cb_user_id)? })
    } else {
        None
    };
    let transport_bits = if assertion.version >= 4 {
        assertion.used_transport
    } else {
        0
    };
    Ok(GetResponse {
        credential_id,
        authenticator_data,
        signature,
        user_handle,
        transport_bits,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_probe_and_cancellation() {
        let Some(version) = api_version() else {
            // Cleanly skip if webauthn.dll is absent on an older environment.
            return;
        };
        assert!(version >= 1);
        assert!(is_platform_authenticator_available().is_ok());
        let token = CancellationToken::new().unwrap();
        assert!(token.cancel().is_ok());
    }
}
