use ring::digest;
use serde_json::{Value, json};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

const MIN_CHALLENGE: usize = 16;
const MAX_CHALLENGE: usize = 1024;
const MIN_TIMEOUT_MS: u32 = 1_000;
const DEFAULT_TIMEOUT_MS: u32 = 60_000;
const MAX_TIMEOUT_MS: u32 = 300_000;
const MAX_DESCRIPTORS: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebAuthnError {
    pub name: &'static str,
    pub message: String,
}

impl WebAuthnError {
    pub fn security(msg: impl Into<String>) -> Self {
        Self {
            name: "SecurityError",
            message: msg.into(),
        }
    }

    pub fn not_allowed(msg: impl Into<String>) -> Self {
        Self {
            name: "NotAllowedError",
            message: msg.into(),
        }
    }

    pub fn not_supported(msg: impl Into<String>) -> Self {
        Self {
            name: "NotSupportedError",
            message: msg.into(),
        }
    }

    pub fn invalid_state(msg: impl Into<String>) -> Self {
        Self {
            name: "InvalidStateError",
            message: msg.into(),
        }
    }
}

pub struct Cancellation {
    cancelled: AtomicBool,
    on_cancel: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl Default for Cancellation {
    fn default() -> Self {
        Self::new()
    }
}

impl Cancellation {
    pub fn new() -> Self {
        Self {
            cancelled: AtomicBool::new(false),
            on_cancel: Mutex::new(None),
        }
    }

    pub fn set_hook(&self, hook: impl FnOnce() + Send + 'static) {
        if let Ok(mut slot) = self.on_cancel.lock() {
            if self.is_cancelled() {
                drop(slot);
                hook();
            } else {
                *slot = Some(Box::new(hook));
            }
        }
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
        if let Ok(mut slot) = self.on_cancel.lock()
            && let Some(hook) = slot.take()
        {
            drop(slot);
            hook();
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CredentialDescriptor {
    pub kind: String,
    pub id: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct ValidatedCreate {
    pub origin: String,
    pub rp_id: String,
    pub rp_name: String,
    pub user_id: Vec<u8>,
    pub user_name: String,
    pub user_display_name: String,
    pub challenge: Vec<u8>,
    pub client_data_json: Vec<u8>,
    pub client_data_hash: [u8; 32],
    pub algs: Vec<i32>,
    pub timeout_ms: u32,
    pub exclude_credentials: Vec<CredentialDescriptor>,
    pub resident_key: Option<String>,
    pub user_verification: Option<String>,
    pub authenticator_attachment: Option<String>,
    pub attestation: String,
}

#[derive(Debug, Clone)]
pub struct ValidatedGet {
    pub origin: String,
    pub rp_id: String,
    pub challenge: Vec<u8>,
    pub client_data_json: Vec<u8>,
    pub client_data_hash: [u8; 32],
    pub timeout_ms: u32,
    pub allow_credentials: Vec<CredentialDescriptor>,
    pub user_verification: Option<String>,
}

#[derive(Debug, Clone)]
pub struct MakeCredentialOutput {
    pub credential_id: Vec<u8>,
    pub attestation_object: Vec<u8>,
    pub transports: Vec<String>,
    pub authenticator_attachment: Option<String>,
}

#[derive(Debug, Clone)]
pub struct GetAssertionOutput {
    pub credential_id: Vec<u8>,
    pub authenticator_data: Vec<u8>,
    pub signature: Vec<u8>,
    pub user_handle: Option<Vec<u8>>,
    pub authenticator_attachment: Option<String>,
}

pub trait Authenticator: Send + Sync {
    fn make_credential(
        &self,
        req: &ValidatedCreate,
        cancel: &Cancellation,
    ) -> Result<MakeCredentialOutput, WebAuthnError>;

    fn get_assertion(
        &self,
        req: &ValidatedGet,
        cancel: &Cancellation,
    ) -> Result<GetAssertionOutput, WebAuthnError>;
}

#[derive(Debug, Clone)]
pub enum FakeBehavior {
    Success,
    UserCancel,
    Delay(Duration),
}

#[derive(Debug, Clone)]
pub struct FakeAuthenticator {
    pub behavior: FakeBehavior,
    pub credential_id: Vec<u8>,
    pub user_handle: Vec<u8>,
}

impl Default for FakeAuthenticator {
    fn default() -> Self {
        Self {
            behavior: FakeBehavior::Success,
            credential_id: b"fake-cred-id-0001".to_vec(),
            user_handle: b"fake-user-0001".to_vec(),
        }
    }
}

impl FakeAuthenticator {
    fn wait_behavior(&self, timeout_ms: u32, cancel: &Cancellation) -> Result<(), WebAuthnError> {
        if cancel.is_cancelled() {
            return Err(WebAuthnError::not_allowed("WebAuthn operation cancelled"));
        }
        match self.behavior {
            FakeBehavior::Success => Ok(()),
            FakeBehavior::UserCancel => {
                Err(WebAuthnError::not_allowed("User cancelled authenticator"))
            }
            FakeBehavior::Delay(delay) => {
                let start = Instant::now();
                let limit = Duration::from_millis(u64::from(timeout_ms));
                let target = delay.min(limit);
                while start.elapsed() < target {
                    if cancel.is_cancelled() {
                        return Err(WebAuthnError::not_allowed("WebAuthn operation cancelled"));
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                if delay > limit {
                    Err(WebAuthnError::not_allowed("WebAuthn operation timed out"))
                } else {
                    Ok(())
                }
            }
        }
    }
}

impl Authenticator for FakeAuthenticator {
    fn make_credential(
        &self,
        req: &ValidatedCreate,
        cancel: &Cancellation,
    ) -> Result<MakeCredentialOutput, WebAuthnError> {
        self.wait_behavior(req.timeout_ms, cancel)?;
        let mut att = Vec::with_capacity(64);
        att.extend_from_slice(b"FAKE-ATT:");
        att.extend_from_slice(&req.client_data_hash[..8]);
        Ok(MakeCredentialOutput {
            credential_id: self.credential_id.clone(),
            attestation_object: att,
            transports: vec!["internal".into()],
            authenticator_attachment: Some("platform".into()),
        })
    }

    fn get_assertion(
        &self,
        req: &ValidatedGet,
        cancel: &Cancellation,
    ) -> Result<GetAssertionOutput, WebAuthnError> {
        self.wait_behavior(req.timeout_ms, cancel)?;
        let rp_hash = digest::digest(&digest::SHA256, req.rp_id.as_bytes());
        let mut auth_data = Vec::with_capacity(37);
        auth_data.extend_from_slice(rp_hash.as_ref());
        auth_data.push(0x05); // UP + UV
        auth_data.extend_from_slice(&1u32.to_be_bytes());
        let mut sig_input = auth_data.clone();
        sig_input.extend_from_slice(&req.client_data_hash);
        let sig = digest::digest(&digest::SHA256, &sig_input)
            .as_ref()
            .to_vec();
        Ok(GetAssertionOutput {
            credential_id: self.credential_id.clone(),
            authenticator_data: auth_data,
            signature: sig,
            user_handle: Some(self.user_handle.clone()),
            authenticator_attachment: Some("platform".into()),
        })
    }
}

pub enum ValidatedRequest {
    Create(ValidatedCreate),
    Get(ValidatedGet),
}

pub fn validate_request(
    origin: &str,
    request_json: &str,
) -> Result<ValidatedRequest, WebAuthnError> {
    let origin_host = parse_secure_origin(origin)?;
    let root: Value = serde_json::from_str(request_json)
        .map_err(|_| WebAuthnError::not_supported("Malformed WebAuthn request"))?;
    let obj = root
        .as_object()
        .ok_or_else(|| WebAuthnError::not_supported("Expected JSON object"))?;
    let op = obj
        .get("op")
        .and_then(Value::as_str)
        .ok_or_else(|| WebAuthnError::not_supported("Missing operation"))?;
    let challenge_b64 = obj
        .get("challenge")
        .and_then(Value::as_str)
        .ok_or_else(|| WebAuthnError::not_supported("Missing challenge"))?;
    let challenge = decode_b64url(challenge_b64)
        .ok_or_else(|| WebAuthnError::not_supported("Invalid base64url challenge"))?;
    if !(MIN_CHALLENGE..=MAX_CHALLENGE).contains(&challenge.len()) {
        return Err(WebAuthnError::not_allowed(
            "Challenge must be between 16 and 1024 bytes",
        ));
    }
    let canonical_challenge = encode_b64url(&challenge);
    let timeout_ms = clamp_timeout(obj.get("timeout").and_then(Value::as_f64));

    match op {
        "create" => {
            let rp = obj
                .get("rp")
                .and_then(Value::as_object)
                .ok_or_else(|| WebAuthnError::not_supported("Missing rp"))?;
            let rp_id = validate_rp_id(&origin_host, rp.get("id").and_then(Value::as_str))?;
            let rp_name = rp
                .get("name")
                .and_then(Value::as_str)
                .filter(|s| s.len() <= 256)
                .unwrap_or(&rp_id)
                .to_owned();
            let user = obj
                .get("user")
                .and_then(Value::as_object)
                .ok_or_else(|| WebAuthnError::not_supported("Missing user"))?;
            let user_id = user
                .get("id")
                .and_then(Value::as_str)
                .and_then(decode_b64url)
                .filter(|b| !b.is_empty() && b.len() <= 64)
                .ok_or_else(|| WebAuthnError::not_allowed("Invalid user.id"))?;
            let user_name = user
                .get("name")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty() && s.len() <= 256)
                .ok_or_else(|| WebAuthnError::not_allowed("Missing user.name"))?
                .to_owned();
            let user_display_name = user
                .get("displayName")
                .and_then(Value::as_str)
                .filter(|s| s.len() <= 256)
                .unwrap_or(&user_name)
                .to_owned();
            let mut algs = Vec::new();
            if let Some(params) = obj.get("pubKeyCredParams").and_then(Value::as_array) {
                for item in params.iter().take(16) {
                    if item.get("type").and_then(Value::as_str) == Some("public-key")
                        && let Some(alg) = item.get("alg").and_then(Value::as_i64)
                        && let Ok(code) = i32::try_from(alg)
                    {
                        algs.push(code);
                    }
                }
            }
            if algs.is_empty() {
                algs.push(-7); // ES256 default
            }
            let exclude_credentials = parse_descriptors(obj.get("excludeCredentials"))?;
            let sel = obj.get("authenticatorSelection").and_then(Value::as_object);
            let resident_key = sel
                .and_then(|s| s.get("residentKey"))
                .and_then(Value::as_str)
                .map(str::to_owned);
            let user_verification = sel
                .and_then(|s| s.get("userVerification"))
                .and_then(Value::as_str)
                .map(str::to_owned);
            let authenticator_attachment = sel
                .and_then(|s| s.get("authenticatorAttachment"))
                .and_then(Value::as_str)
                .map(str::to_owned);
            let attestation = obj
                .get("attestation")
                .and_then(Value::as_str)
                .unwrap_or("none")
                .to_owned();
            let (client_data_json, client_data_hash) =
                build_client_data("webauthn.create", &canonical_challenge, origin)?;
            Ok(ValidatedRequest::Create(ValidatedCreate {
                origin: origin.to_owned(),
                rp_id,
                rp_name,
                user_id,
                user_name,
                user_display_name,
                challenge,
                client_data_json,
                client_data_hash,
                algs,
                timeout_ms,
                exclude_credentials,
                resident_key,
                user_verification,
                authenticator_attachment,
                attestation,
            }))
        }
        "get" => {
            let rp_id = validate_rp_id(&origin_host, obj.get("rpId").and_then(Value::as_str))?;
            let allow_credentials = parse_descriptors(obj.get("allowCredentials"))?;
            let user_verification = obj
                .get("userVerification")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let (client_data_json, client_data_hash) =
                build_client_data("webauthn.get", &canonical_challenge, origin)?;
            Ok(ValidatedRequest::Get(ValidatedGet {
                origin: origin.to_owned(),
                rp_id,
                challenge,
                client_data_json,
                client_data_hash,
                timeout_ms,
                allow_credentials,
                user_verification,
            }))
        }
        _ => Err(WebAuthnError::not_supported(
            "Unsupported WebAuthn operation",
        )),
    }
}

pub fn execute(
    auth: &dyn Authenticator,
    origin: &str,
    request_json: &str,
    cancel: &Cancellation,
) -> (bool, String) {
    let reply = match validate_request(origin, request_json) {
        Ok(ValidatedRequest::Create(req)) => auth.make_credential(&req, cancel).map(|out| {
            json!({
                "op": "create",
                "id": encode_b64url(&out.credential_id),
                "authenticatorAttachment": out.authenticator_attachment,
                "clientDataJSON": encode_b64url(&req.client_data_json),
                "attestationObject": encode_b64url(&out.attestation_object),
                "transports": out.transports,
            })
        }),
        Ok(ValidatedRequest::Get(req)) => auth.get_assertion(&req, cancel).map(|out| {
            json!({
                "op": "get",
                "id": encode_b64url(&out.credential_id),
                "authenticatorAttachment": out.authenticator_attachment,
                "clientDataJSON": encode_b64url(&req.client_data_json),
                "authenticatorData": encode_b64url(&out.authenticator_data),
                "signature": encode_b64url(&out.signature),
                "userHandle": out.user_handle.as_deref().map(encode_b64url),
            })
        }),
        Err(err) => Err(err),
    };

    match reply {
        Ok(val) => (true, val.to_string()),
        Err(err) => (
            false,
            json!({ "name": err.name, "message": err.message }).to_string(),
        ),
    }
}

pub fn default_authenticator() -> Arc<dyn Authenticator> {
    Arc::new(FakeAuthenticator::default())
}

pub struct WindowsAuthenticator {
    hwnd: Option<isize>,
}

impl WindowsAuthenticator {
    pub fn new(hwnd: Option<isize>) -> Self {
        Self { hwnd }
    }
}

fn map_win_error(err: winwebauthn::Error) -> WebAuthnError {
    match err {
        winwebauthn::Error::Cancelled | winwebauthn::Error::NotAllowed => {
            WebAuthnError::not_allowed("Windows WebAuthn cancelled or not allowed")
        }
        winwebauthn::Error::NotSupported | winwebauthn::Error::Unavailable => {
            WebAuthnError::not_supported("Windows WebAuthn unavailable")
        }
        winwebauthn::Error::Failed(hr) => {
            WebAuthnError::not_allowed(format!("Windows WebAuthn error {hr:#x}"))
        }
    }
}

fn map_transports(bits: u32) -> Vec<String> {
    let mut out = Vec::new();
    for (flag, name) in [
        (0x01, "usb"),
        (0x02, "nfc"),
        (0x04, "ble"),
        (0x10, "internal"),
        (0x20, "hybrid"),
        (0x40, "smart-card"),
    ] {
        if (bits & flag) != 0 {
            out.push(name.into());
        }
    }
    if out.is_empty() {
        out.push("internal".into());
    }
    out
}

impl Authenticator for WindowsAuthenticator {
    fn make_credential(
        &self,
        req: &ValidatedCreate,
        cancel: &Cancellation,
    ) -> Result<MakeCredentialOutput, WebAuthnError> {
        if cancel.is_cancelled() {
            return Err(WebAuthnError::not_allowed("WebAuthn operation cancelled"));
        }
        let token = winwebauthn::CancellationToken::new().ok();
        if let Some(t) = token {
            cancel.set_hook(move || {
                let _ = t.cancel();
            });
        }
        let exclude: Vec<&[u8]> = req
            .exclude_credentials
            .iter()
            .map(|c| c.id.as_slice())
            .collect();
        let res = winwebauthn::make_credential(&winwebauthn::CreateRequest {
            hwnd: self.hwnd,
            rp_id: &req.rp_id,
            rp_name: &req.rp_name,
            user_id: &req.user_id,
            user_name: &req.user_name,
            user_display_name: &req.user_display_name,
            client_data_json: &req.client_data_json,
            algs: &req.algs,
            timeout_ms: req.timeout_ms,
            exclude_ids: &exclude,
            resident_key: req.resident_key.as_deref() == Some("required"),
            user_verification: req.user_verification.as_deref(),
            authenticator_attachment: req.authenticator_attachment.as_deref(),
            attestation: &req.attestation,
            cancel: token,
        })
        .map_err(map_win_error)?;
        Ok(MakeCredentialOutput {
            credential_id: res.credential_id,
            attestation_object: res.attestation_object,
            transports: map_transports(res.transport_bits),
            authenticator_attachment: req.authenticator_attachment.clone(),
        })
    }

    fn get_assertion(
        &self,
        req: &ValidatedGet,
        cancel: &Cancellation,
    ) -> Result<GetAssertionOutput, WebAuthnError> {
        if cancel.is_cancelled() {
            return Err(WebAuthnError::not_allowed("WebAuthn operation cancelled"));
        }
        let token = winwebauthn::CancellationToken::new().ok();
        if let Some(t) = token {
            cancel.set_hook(move || {
                let _ = t.cancel();
            });
        }
        let allow: Vec<&[u8]> = req
            .allow_credentials
            .iter()
            .map(|c| c.id.as_slice())
            .collect();
        let res = winwebauthn::get_assertion(&winwebauthn::GetRequest {
            hwnd: self.hwnd,
            rp_id: &req.rp_id,
            client_data_json: &req.client_data_json,
            timeout_ms: req.timeout_ms,
            allow_ids: &allow,
            user_verification: req.user_verification.as_deref(),
            cancel: token,
        })
        .map_err(map_win_error)?;
        Ok(GetAssertionOutput {
            credential_id: res.credential_id,
            authenticator_data: res.authenticator_data,
            signature: res.signature,
            user_handle: res.user_handle,
            authenticator_attachment: None,
        })
    }
}

fn parse_descriptors(val: Option<&Value>) -> Result<Vec<CredentialDescriptor>, WebAuthnError> {
    let Some(arr) = val.and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    if arr.len() > MAX_DESCRIPTORS {
        return Err(WebAuthnError::not_allowed(
            "Too many credential descriptors",
        ));
    }
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let kind = item
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("public-key");
        let id = item
            .get("id")
            .and_then(Value::as_str)
            .and_then(decode_b64url)
            .filter(|b| !b.is_empty() && b.len() <= 1024)
            .ok_or_else(|| WebAuthnError::not_allowed("Invalid credential descriptor id"))?;
        out.push(CredentialDescriptor {
            kind: kind.to_owned(),
            id,
        });
    }
    Ok(out)
}

fn build_client_data(
    typ: &str,
    challenge_b64: &str,
    origin: &str,
) -> Result<(Vec<u8>, [u8; 32]), WebAuthnError> {
    let bytes = serde_json::to_vec(&json!({
        "type": typ,
        "challenge": challenge_b64,
        "origin": origin,
        "crossOrigin": false,
    }))
    .map_err(|_| WebAuthnError::invalid_state("Failed to encode clientDataJSON"))?;
    let hash_val = digest::digest(&digest::SHA256, &bytes);
    let mut hash = [0u8; 32];
    hash.copy_from_slice(hash_val.as_ref());
    Ok((bytes, hash))
}

fn clamp_timeout(raw: Option<f64>) -> u32 {
    match raw {
        Some(ms) if ms.is_finite() && ms >= 0.0 => {
            (ms as u64).clamp(u64::from(MIN_TIMEOUT_MS), u64::from(MAX_TIMEOUT_MS)) as u32
        }
        _ => DEFAULT_TIMEOUT_MS,
    }
}

fn parse_secure_origin(origin: &str) -> Result<String, WebAuthnError> {
    let (is_https, rest) = if let Some(rest) = origin.strip_prefix("https://") {
        (true, rest)
    } else if let Some(rest) = origin.strip_prefix("http://") {
        (false, rest)
    } else {
        return Err(WebAuthnError::security("WebAuthn requires a secure origin"));
    };
    if rest.is_empty() || rest.contains(['/', '?', '#', '@']) {
        return Err(WebAuthnError::security("Invalid origin format"));
    }
    let host = if let Some(after_bracket) = rest.strip_prefix('[') {
        let end = after_bracket
            .find(']')
            .ok_or_else(|| WebAuthnError::security("Invalid IPv6 origin"))?;
        let ip = &after_bracket[..end];
        let tail = &after_bracket[end + 1..];
        if !tail.is_empty() && !tail.strip_prefix(':').is_some_and(valid_port) {
            return Err(WebAuthnError::security("Invalid origin port"));
        }
        ip.to_ascii_lowercase()
    } else if let Some((h, port)) = rest.split_once(':') {
        if !valid_port(port) {
            return Err(WebAuthnError::security("Invalid origin port"));
        }
        h.to_ascii_lowercase()
    } else {
        rest.to_ascii_lowercase()
    };
    if !is_valid_host(&host) {
        return Err(WebAuthnError::security("Invalid origin host"));
    }
    if !is_https && host != "127.0.0.1" && host != "localhost" && host != "::1" {
        return Err(WebAuthnError::security(
            "WebAuthn requires HTTPS or loopback origin",
        ));
    }
    Ok(host)
}

fn valid_port(port: &str) -> bool {
    !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) && port.parse::<u16>().is_ok()
}

fn is_valid_host(host: &str) -> bool {
    if host.parse::<std::net::IpAddr>().is_ok() {
        return true;
    }
    is_valid_domain(host)
}

fn is_valid_domain(domain: &str) -> bool {
    if domain.is_empty() || domain.len() > 253 || domain.starts_with('.') || domain.ends_with('.') {
        return false;
    }
    domain.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    })
}

fn validate_rp_id(origin_host: &str, requested: Option<&str>) -> Result<String, WebAuthnError> {
    let rp_id = match requested {
        Some(s) if !s.is_empty() => s.to_ascii_lowercase(),
        _ => return Ok(origin_host.to_owned()),
    };
    if !is_valid_host(&rp_id) {
        return Err(WebAuthnError::security("Invalid rpId"));
    }
    if origin_host.parse::<std::net::IpAddr>().is_ok() {
        if rp_id == origin_host {
            return Ok(rp_id);
        }
        return Err(WebAuthnError::security("rpId does not match IP origin"));
    }
    if rp_id == origin_host {
        return Ok(rp_id);
    }
    if rp_id.contains('.') && origin_host.ends_with(&format!(".{rp_id}")) {
        return Ok(rp_id);
    }
    Err(WebAuthnError::security(
        "rpId is not a valid suffix of origin",
    ))
}

const B64_URL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

pub fn encode_b64url(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(*chunk.get(1).unwrap_or(&0));
        let b2 = u32::from(*chunk.get(2).unwrap_or(&0));
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64_URL[((n >> 18) & 63) as usize] as char);
        out.push(B64_URL[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(B64_URL[((n >> 6) & 63) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(B64_URL[(n & 63) as usize] as char);
        }
    }
    out
}

pub fn decode_b64url(input: &str) -> Option<Vec<u8>> {
    let s = input.trim_end_matches('=');
    if s.len() % 4 == 1 {
        return None;
    }
    let val = |b: u8| -> Option<u32> {
        match b {
            b'A'..=b'Z' => Some(u32::from(b - b'A')),
            b'a'..=b'z' => Some(u32::from(b - b'a') + 26),
            b'0'..=b'9' => Some(u32::from(b - b'0') + 52),
            b'-' => Some(62),
            b'_' => Some(63),
            _ => None,
        }
    };
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    for chunk in s.as_bytes().chunks(4) {
        let a = val(chunk[0])?;
        let b = val(chunk[1])?;
        out.push(((a << 2) | (b >> 4)) as u8);
        if chunk.len() > 2 {
            let c = val(chunk[2])?;
            out.push((((b & 15) << 4) | (c >> 2)) as u8);
            if chunk.len() > 3 {
                let d = val(chunk[3])?;
                out.push((((c & 3) << 6) | d) as u8);
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_create(rp_id: Option<&str>, challenge_len: usize, timeout: Option<u64>) -> String {
        let challenge = encode_b64url(&vec![0xAB; challenge_len]);
        let user_id = encode_b64url(b"user-1");
        json!({
            "op": "create",
            "rp": { "id": rp_id, "name": "Example" },
            "user": { "id": user_id, "name": "alice", "displayName": "Alice" },
            "challenge": challenge,
            "timeout": timeout,
        })
        .to_string()
    }

    #[test]
    fn validates_origin_rpid_challenge_and_timeout() {
        let auth = FakeAuthenticator::default();
        let cancel = Cancellation::new();

        // Valid HTTPS subdomain with parent rpId
        let req = sample_create(Some("example.com"), 32, Some(999_999));
        let Ok(ValidatedRequest::Create(c)) = validate_request("https://login.example.com", &req)
        else {
            panic!("expected valid create");
        };
        assert_eq!(c.rp_id, "example.com");
        assert_eq!(c.timeout_ms, 300_000);
        let client: Value = serde_json::from_slice(&c.client_data_json).unwrap();
        assert_eq!(client["origin"], "https://login.example.com");
        assert_eq!(client["type"], "webauthn.create");
        assert_eq!(client["crossOrigin"], false);

        // Execute succeeds
        let (ok, payload) = execute(&auth, "https://login.example.com", &req, &cancel);
        assert!(ok, "{payload}");

        // Loopback HTTP allowed when rpId matches host
        assert!(
            validate_request(
                "http://127.0.0.1:8080",
                &sample_create(Some("127.0.0.1"), 16, None)
            )
            .is_ok()
        );

        // Reject insecure non-loopback HTTP
        assert_eq!(
            validate_request("http://example.com", &sample_create(None, 32, None))
                .err()
                .unwrap()
                .name,
            "SecurityError"
        );

        // Reject spoofed rpId / public suffix / unrelated domain
        for bad_rp in ["evil.com", "com", "notexample.com", "example.com:443"] {
            assert_eq!(
                validate_request(
                    "https://login.example.com",
                    &sample_create(Some(bad_rp), 32, None)
                )
                .err()
                .unwrap()
                .name,
                "SecurityError",
                "should reject rpId {bad_rp}"
            );
        }

        // Reject short or oversized challenge
        assert_eq!(
            validate_request("https://example.com", &sample_create(None, 15, None))
                .err()
                .unwrap()
                .name,
            "NotAllowedError"
        );
        assert_eq!(
            validate_request("https://example.com", &sample_create(None, 1025, None))
                .err()
                .unwrap()
                .name,
            "NotAllowedError"
        );
    }

    #[test]
    fn cancellation_and_timeout_work() {
        let cancel_auth = FakeAuthenticator {
            behavior: FakeBehavior::Delay(Duration::from_millis(2000)),
            ..Default::default()
        };
        let cancel = Cancellation::new();
        cancel.cancel();
        let req = sample_create(None, 32, Some(1_000));
        let (ok, payload) = execute(&cancel_auth, "https://example.com", &req, &cancel);
        assert!(!ok);
        assert!(payload.contains("NotAllowedError"));

        // Timeout triggered when authenticator takes longer than clamped timeout
        let slow_auth = FakeAuthenticator {
            behavior: FakeBehavior::Delay(Duration::from_millis(1200)),
            ..Default::default()
        };
        let fresh = Cancellation::new();
        let req_short = sample_create(None, 32, Some(50)); // clamps to 1000ms
        let (ok, payload) = execute(&slow_auth, "https://example.com", &req_short, &fresh);
        assert!(!ok);
        assert!(payload.contains("timed out"));
    }

    #[test]
    fn windows_authenticator_respects_precancel() {
        let win_auth = WindowsAuthenticator::new(None);
        let cancel = Cancellation::new();
        cancel.cancel();
        let req = sample_create(None, 32, Some(5000));
        let (ok, payload) = execute(&win_auth, "https://example.com", &req, &cancel);
        assert!(!ok);
        assert!(payload.contains("NotAllowedError"));
    }
}
