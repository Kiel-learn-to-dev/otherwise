use boa_engine::{
    Context, JsNativeError, JsObject, JsResult, JsString, JsValue, NativeFunction, js_string,
    object::builtins::{JsArrayBuffer, JsTypedArray, JsUint8Array},
};
use ring::{
    aead::{AES_128_GCM, AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey},
    digest,
    hkdf::{HKDF_SHA256, HKDF_SHA384, HKDF_SHA512, KeyType, Salt},
    hmac, pbkdf2,
    rand::{SecureRandom, SystemRandom},
    signature::{
        ECDSA_P256_SHA256_FIXED, ECDSA_P256_SHA256_FIXED_SIGNING, ECDSA_P384_SHA384_FIXED,
        ECDSA_P384_SHA384_FIXED_SIGNING, ED25519, EcdsaKeyPair, Ed25519KeyPair, KeyPair,
        UnparsedPublicKey,
    },
};
use std::{cell::RefCell, collections::HashMap};

const MAX_BYTES: usize = 65_536;
const MAX_KEYS: usize = 256;
const MAX_PBKDF2_ITERATIONS: u32 = 1_000_000;

const USAGE_SIGN: u8 = 1;
const USAGE_VERIFY: u8 = 2;
const USAGE_ENCRYPT: u8 = 4;
const USAGE_DECRYPT: u8 = 8;
const USAGE_DERIVE_BITS: u8 = 16;

#[derive(Clone, Copy, PartialEq, Eq)]
enum HashAlg {
    Sha256,
    Sha384,
    Sha512,
}

impl HashAlg {
    fn parse(name: &str) -> JsResult<Self> {
        match name {
            "SHA-256" => Ok(Self::Sha256),
            "SHA-384" => Ok(Self::Sha384),
            "SHA-512" => Ok(Self::Sha512),
            _ => Err(not_supported("Unsupported hash algorithm")),
        }
    }

    fn digest_alg(self) -> &'static digest::Algorithm {
        match self {
            Self::Sha256 => &digest::SHA256,
            Self::Sha384 => &digest::SHA384,
            Self::Sha512 => &digest::SHA512,
        }
    }

    fn hmac_alg(self) -> hmac::Algorithm {
        match self {
            Self::Sha256 => hmac::HMAC_SHA256,
            Self::Sha384 => hmac::HMAC_SHA384,
            Self::Sha512 => hmac::HMAC_SHA512,
        }
    }

    fn pbkdf2_alg(self) -> pbkdf2::Algorithm {
        match self {
            Self::Sha256 => pbkdf2::PBKDF2_HMAC_SHA256,
            Self::Sha384 => pbkdf2::PBKDF2_HMAC_SHA384,
            Self::Sha512 => pbkdf2::PBKDF2_HMAC_SHA512,
        }
    }

    fn hkdf_alg(self) -> ring::hkdf::Algorithm {
        match self {
            Self::Sha256 => HKDF_SHA256,
            Self::Sha384 => HKDF_SHA384,
            Self::Sha512 => HKDF_SHA512,
        }
    }

    fn default_hmac_bits(self) -> usize {
        match self {
            Self::Sha256 => 512,
            Self::Sha384 | Self::Sha512 => 1024,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Curve {
    P256,
    P384,
}

impl Curve {
    fn parse(name: &str) -> JsResult<Self> {
        match name {
            "P-256" => Ok(Self::P256),
            "P-384" => Ok(Self::P384),
            _ => Err(not_supported("Unsupported curve")),
        }
    }

    fn signing_alg(self) -> &'static ring::signature::EcdsaSigningAlgorithm {
        match self {
            Self::P256 => &ECDSA_P256_SHA256_FIXED_SIGNING,
            Self::P384 => &ECDSA_P384_SHA384_FIXED_SIGNING,
        }
    }

    fn verify_alg(self) -> &'static ring::signature::EcdsaVerificationAlgorithm {
        match self {
            Self::P256 => &ECDSA_P256_SHA256_FIXED,
            Self::P384 => &ECDSA_P384_SHA384_FIXED,
        }
    }

    fn required_hash(self) -> HashAlg {
        match self {
            Self::P256 => HashAlg::Sha256,
            Self::P384 => HashAlg::Sha384,
        }
    }

    fn public_len(self) -> usize {
        match self {
            Self::P256 => 65,
            Self::P384 => 97,
        }
    }
}

enum KeyMaterial {
    Hmac { hash: HashAlg, bytes: Vec<u8> },
    AesGcm { bits: u16, bytes: Vec<u8> },
    EcdsaPrivate { curve: Curve, pkcs8: Vec<u8> },
    EcdsaPublic { curve: Curve, raw: Vec<u8> },
    Ed25519Private { pkcs8: Vec<u8> },
    Ed25519Public { raw: Vec<u8> },
    KdfSecret { is_hkdf: bool, bytes: Vec<u8> },
}

struct StoredKey {
    extractable: bool,
    usages: u8,
    material: KeyMaterial,
}

struct KeyStore {
    rng: SystemRandom,
    next_id: u32,
    keys: HashMap<u32, StoredKey>,
}

impl KeyStore {
    fn new() -> Self {
        Self {
            rng: SystemRandom::new(),
            next_id: 1,
            keys: HashMap::new(),
        }
    }

    fn insert(&mut self, key: StoredKey) -> JsResult<u32> {
        if self.keys.len() >= MAX_KEYS {
            return Err(op_error("Key store limit exceeded"));
        }
        let id = self.next_id;
        self.next_id = self
            .next_id
            .checked_add(1)
            .ok_or_else(|| op_error("Key ID overflow"))?;
        self.keys.insert(id, key);
        Ok(id)
    }

    fn get(&self, id: u32, required_usage: u8) -> JsResult<&StoredKey> {
        let key = self
            .keys
            .get(&id)
            .ok_or_else(|| invalid_access("Unknown CryptoKey"))?;
        if (key.usages & required_usage) == 0 {
            return Err(invalid_access("CryptoKey does not allow requested usage"));
        }
        Ok(key)
    }
}

struct HkdfLen(usize);
impl KeyType for HkdfLen {
    fn len(&self) -> usize {
        self.0
    }
}

type BuiltinFn = fn(&JsValue, &[JsValue], &mut Context) -> JsResult<JsValue>;

pub(crate) fn install(cx: &mut Context) -> JsResult<()> {
    cx.insert_data(RefCell::new(KeyStore::new()));
    let builtins: [(&str, usize, BuiltinFn); 10] = [
        ("__crypto_random", 1, get_random_values),
        ("__crypto_uuid", 0, random_uuid),
        ("__crypto_digest", 2, digest_call),
        ("__crypto_gen", 5, generate_key),
        ("__crypto_import", 6, import_key),
        ("__crypto_export", 2, export_key),
        ("__crypto_sign", 4, sign_call),
        ("__crypto_verify", 5, verify_call),
        ("__crypto_aead", 6, aead_call),
        ("__crypto_derive", 7, derive_bits),
    ];
    for (name, len, func) in builtins {
        cx.register_global_builtin_callable(
            js_string!(name),
            len,
            NativeFunction::from_fn_ptr(func),
        )?;
    }
    cx.eval(boa_engine::Source::from_bytes(include_str!("crypto.js")))?;
    cx.run_jobs()?;
    Ok(())
}

fn not_supported(msg: &str) -> boa_engine::JsError {
    JsNativeError::typ()
        .with_message(format!("NotSupportedError: {msg}"))
        .into()
}

fn invalid_access(msg: &str) -> boa_engine::JsError {
    JsNativeError::typ()
        .with_message(format!("InvalidAccessError: {msg}"))
        .into()
}

fn op_error(msg: &str) -> boa_engine::JsError {
    JsNativeError::typ()
        .with_message(format!("OperationError: {msg}"))
        .into()
}

fn arg_str(args: &[JsValue], idx: usize) -> JsResult<String> {
    args.get(idx)
        .and_then(JsValue::as_string)
        .filter(|s| s.len() <= 256)
        .map(|s| s.to_std_string_lossy())
        .ok_or_else(|| JsNativeError::typ().with_message("Expected string").into())
}

fn arg_bool(args: &[JsValue], idx: usize) -> JsResult<bool> {
    args.get(idx)
        .and_then(JsValue::as_boolean)
        .ok_or_else(|| JsNativeError::typ().with_message("Expected boolean").into())
}

fn arg_u32(args: &[JsValue], idx: usize) -> JsResult<u32> {
    let n = args
        .get(idx)
        .and_then(JsValue::as_number)
        .filter(|n| n.is_finite() && *n >= 0.0 && *n <= f64::from(u32::MAX))
        .ok_or_else(|| {
            boa_engine::JsError::from(JsNativeError::typ().with_message("Expected integer"))
        })?;
    Ok(n as u32)
}

fn arg_bytes(args: &[JsValue], idx: usize, cx: &mut Context) -> JsResult<Vec<u8>> {
    let obj = args
        .get(idx)
        .and_then(JsValue::as_object)
        .ok_or_else(|| JsNativeError::typ().with_message("Expected Uint8Array"))?;
    let ta = JsUint8Array::from_object(obj)?;
    let bytes = ta.to_vec(cx)?;
    if bytes.len() > MAX_BYTES {
        return Err(op_error("Input exceeds 65536 bytes"));
    }
    Ok(bytes)
}

fn to_array_buffer(bytes: &[u8], cx: &mut Context) -> JsResult<JsValue> {
    let buf = JsArrayBuffer::new(bytes.len(), cx)?;
    if !bytes.is_empty() {
        let mut data = buf
            .data_mut()
            .ok_or_else(|| op_error("Failed to access ArrayBuffer"))?;
        data.copy_from_slice(bytes);
    }
    Ok(buf.into())
}

fn store(cx: &Context) -> JsResult<&RefCell<KeyStore>> {
    cx.get_data::<RefCell<KeyStore>>()
        .ok_or_else(|| op_error("Crypto store unavailable"))
}

fn get_random_values(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let obj = args
        .first()
        .and_then(JsValue::as_object)
        .ok_or_else(|| JsNativeError::typ().with_message("Expected TypedArray"))?;
    let ta = JsTypedArray::from_object(obj)?;
    let len = ta.byte_length(cx)?;
    let offset = ta.byte_offset(cx)?;
    if len > MAX_BYTES {
        return Err(op_error("QuotaExceededError"));
    }
    if len == 0 {
        return Ok(args[0].clone());
    }
    let buf_val = ta.buffer(cx)?;
    let buf_obj = buf_val
        .as_object()
        .ok_or_else(|| op_error("Missing backing ArrayBuffer"))?;
    let buf = JsArrayBuffer::from_object(buf_obj)?;
    let mut data = buf
        .data_mut()
        .ok_or_else(|| op_error("Detached ArrayBuffer"))?;
    let end = offset
        .checked_add(len)
        .filter(|&e| e <= data.len())
        .ok_or_else(|| op_error("TypedArray out of bounds"))?;
    let rng = &store(cx)?.borrow().rng;
    rng.fill(&mut data[offset..end])
        .map_err(|_| op_error("RNG failure"))?;
    Ok(args[0].clone())
}

fn random_uuid(_: &JsValue, _: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let mut b = [0u8; 16];
    store(cx)?
        .borrow()
        .rng
        .fill(&mut b)
        .map_err(|_| op_error("RNG failure"))?;
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let uuid = format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        b[0],
        b[1],
        b[2],
        b[3],
        b[4],
        b[5],
        b[6],
        b[7],
        b[8],
        b[9],
        b[10],
        b[11],
        b[12],
        b[13],
        b[14],
        b[15]
    );
    Ok(JsString::from(uuid).into())
}

fn digest_call(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let hash = HashAlg::parse(&arg_str(args, 0)?)?;
    let data = arg_bytes(args, 1, cx)?;
    let out = digest::digest(hash.digest_alg(), &data);
    to_array_buffer(out.as_ref(), cx)
}

fn generate_key(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let alg = arg_str(args, 0)?;
    let param = arg_str(args, 1)?;
    let bits = arg_u32(args, 2)? as usize;
    let extractable = arg_bool(args, 3)?;
    let usages = arg_u32(args, 4)? as u8;

    enum Generated {
        Secret(u32, u32, u8),
        Pair(u32, u32, u8, u8),
    }

    let generated = {
        let mut ks = store(cx)?.borrow_mut();
        match alg.as_str() {
            "HMAC" => {
                if usages == 0 || (usages & !(USAGE_SIGN | USAGE_VERIFY)) != 0 {
                    return Err(invalid_access("Invalid HMAC key usages"));
                }
                let hash = HashAlg::parse(&param)?;
                let bits = if bits == 0 {
                    hash.default_hmac_bits()
                } else {
                    bits
                };
                if bits == 0 || !bits.is_multiple_of(8) || bits > 8192 {
                    return Err(op_error("Invalid HMAC key length"));
                }
                let mut bytes = vec![0u8; bits / 8];
                ks.rng
                    .fill(&mut bytes)
                    .map_err(|_| op_error("RNG failure"))?;
                let id = ks.insert(StoredKey {
                    extractable,
                    usages,
                    material: KeyMaterial::Hmac { hash, bytes },
                })?;
                Generated::Secret(id, bits as u32, usages)
            }
            "AES-GCM" => {
                if usages == 0 || (usages & !(USAGE_ENCRYPT | USAGE_DECRYPT)) != 0 {
                    return Err(invalid_access("Invalid AES-GCM key usages"));
                }
                if bits != 128 && bits != 256 {
                    return Err(op_error("AES-GCM length must be 128 or 256"));
                }
                let mut bytes = vec![0u8; bits / 8];
                ks.rng
                    .fill(&mut bytes)
                    .map_err(|_| op_error("RNG failure"))?;
                let id = ks.insert(StoredKey {
                    extractable,
                    usages,
                    material: KeyMaterial::AesGcm {
                        bits: bits as u16,
                        bytes,
                    },
                })?;
                Generated::Secret(id, bits as u32, usages)
            }
            "ECDSA" => {
                if usages == 0 || (usages & !(USAGE_SIGN | USAGE_VERIFY)) != 0 {
                    return Err(invalid_access("Invalid ECDSA key usages"));
                }
                let curve = Curve::parse(&param)?;
                let doc = EcdsaKeyPair::generate_pkcs8(curve.signing_alg(), &ks.rng)
                    .map_err(|_| op_error("ECDSA key generation failed"))?;
                let pair = EcdsaKeyPair::from_pkcs8(curve.signing_alg(), doc.as_ref(), &ks.rng)
                    .map_err(|_| op_error("ECDSA key parse failed"))?;
                let pub_raw = pair.public_key().as_ref().to_vec();
                let pub_usages = usages & USAGE_VERIFY;
                let priv_usages = usages & USAGE_SIGN;
                let pub_id = ks.insert(StoredKey {
                    extractable: true,
                    usages: pub_usages,
                    material: KeyMaterial::EcdsaPublic {
                        curve,
                        raw: pub_raw,
                    },
                })?;
                let priv_id = ks.insert(StoredKey {
                    extractable,
                    usages: priv_usages,
                    material: KeyMaterial::EcdsaPrivate {
                        curve,
                        pkcs8: doc.as_ref().to_vec(),
                    },
                })?;
                Generated::Pair(pub_id, priv_id, pub_usages, priv_usages)
            }
            "ED25519" => {
                if usages == 0 || (usages & !(USAGE_SIGN | USAGE_VERIFY)) != 0 {
                    return Err(invalid_access("Invalid Ed25519 key usages"));
                }
                let doc = Ed25519KeyPair::generate_pkcs8(&ks.rng)
                    .map_err(|_| op_error("Ed25519 key generation failed"))?;
                let pair = Ed25519KeyPair::from_pkcs8(doc.as_ref())
                    .map_err(|_| op_error("Ed25519 key parse failed"))?;
                let pub_raw = pair.public_key().as_ref().to_vec();
                let pub_usages = usages & USAGE_VERIFY;
                let priv_usages = usages & USAGE_SIGN;
                let pub_id = ks.insert(StoredKey {
                    extractable: true,
                    usages: pub_usages,
                    material: KeyMaterial::Ed25519Public { raw: pub_raw },
                })?;
                let priv_id = ks.insert(StoredKey {
                    extractable,
                    usages: priv_usages,
                    material: KeyMaterial::Ed25519Private {
                        pkcs8: doc.as_ref().to_vec(),
                    },
                })?;
                Generated::Pair(pub_id, priv_id, pub_usages, priv_usages)
            }
            _ => return Err(not_supported("Unsupported generateKey algorithm")),
        }
    };
    match generated {
        Generated::Secret(id, bits, usages) => secret_result(id, bits, usages, cx),
        Generated::Pair(pub_id, priv_id, pub_u, priv_u) => {
            pair_result(pub_id, priv_id, pub_u, priv_u, cx)
        }
    }
}

fn secret_result(id: u32, bits: u32, usages: u8, cx: &mut Context) -> JsResult<JsValue> {
    let obj = JsObject::with_object_proto(cx.intrinsics());
    obj.set(js_string!("id"), JsValue::from(id), false, cx)?;
    obj.set(js_string!("bits"), JsValue::from(bits), false, cx)?;
    obj.set(js_string!("usages"), JsValue::from(usages), false, cx)?;
    Ok(obj.into())
}

fn pair_result(
    pub_id: u32,
    priv_id: u32,
    pub_usages: u8,
    priv_usages: u8,
    cx: &mut Context,
) -> JsResult<JsValue> {
    let obj = JsObject::with_object_proto(cx.intrinsics());
    obj.set(js_string!("publicId"), JsValue::from(pub_id), false, cx)?;
    obj.set(js_string!("privateId"), JsValue::from(priv_id), false, cx)?;
    obj.set(
        js_string!("publicUsages"),
        JsValue::from(pub_usages),
        false,
        cx,
    )?;
    obj.set(
        js_string!("privateUsages"),
        JsValue::from(priv_usages),
        false,
        cx,
    )?;
    Ok(obj.into())
}

fn import_key(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let fmt = arg_str(args, 0)?;
    let bytes = arg_bytes(args, 1, cx)?;
    let alg = arg_str(args, 2)?;
    let param = arg_str(args, 3)?;
    let extractable = arg_bool(args, 4)?;
    let usages = arg_u32(args, 5)? as u8;

    let (key_type, material) = match (fmt.as_str(), alg.as_str()) {
        ("raw", "HMAC") => {
            if usages == 0 || (usages & !(USAGE_SIGN | USAGE_VERIFY)) != 0 || bytes.is_empty() {
                return Err(invalid_access("Invalid HMAC import"));
            }
            (
                "secret",
                KeyMaterial::Hmac {
                    hash: HashAlg::parse(&param)?,
                    bytes,
                },
            )
        }
        ("raw", "AES-GCM") => {
            if usages == 0 || (usages & !(USAGE_ENCRYPT | USAGE_DECRYPT)) != 0 {
                return Err(invalid_access("Invalid AES-GCM usages"));
            }
            let bits = match bytes.len() {
                16 => 128,
                32 => 256,
                _ => return Err(op_error("AES-GCM raw key must be 16 or 32 bytes")),
            };
            ("secret", KeyMaterial::AesGcm { bits, bytes })
        }
        ("raw", "ECDSA") => {
            if (usages & !USAGE_VERIFY) != 0 {
                return Err(invalid_access("ECDSA raw public key only allows verify"));
            }
            let curve = Curve::parse(&param)?;
            if bytes.len() != curve.public_len() || bytes.first() != Some(&0x04) {
                return Err(op_error("Invalid uncompressed ECDSA public key"));
            }
            ("public", KeyMaterial::EcdsaPublic { curve, raw: bytes })
        }
        ("pkcs8", "ECDSA") => {
            if (usages & !USAGE_SIGN) != 0 {
                return Err(invalid_access("ECDSA pkcs8 key only allows sign"));
            }
            let curve = Curve::parse(&param)?;
            let rng = &store(cx)?.borrow().rng;
            EcdsaKeyPair::from_pkcs8(curve.signing_alg(), &bytes, rng)
                .map_err(|_| op_error("Invalid ECDSA pkcs8 key"))?;
            (
                "private",
                KeyMaterial::EcdsaPrivate {
                    curve,
                    pkcs8: bytes,
                },
            )
        }
        ("raw", "ED25519") => {
            if (usages & !USAGE_VERIFY) != 0 || bytes.len() != 32 {
                return Err(invalid_access("Invalid Ed25519 raw public key"));
            }
            ("public", KeyMaterial::Ed25519Public { raw: bytes })
        }
        ("pkcs8", "ED25519") => {
            if (usages & !USAGE_SIGN) != 0 {
                return Err(invalid_access("Ed25519 pkcs8 key only allows sign"));
            }
            Ed25519KeyPair::from_pkcs8(&bytes)
                .map_err(|_| op_error("Invalid Ed25519 pkcs8 key"))?;
            ("private", KeyMaterial::Ed25519Private { pkcs8: bytes })
        }
        ("raw", "PBKDF2" | "HKDF") => {
            if extractable || usages != USAGE_DERIVE_BITS {
                return Err(invalid_access(
                    "KDF keys must be non-extractable deriveBits",
                ));
            }
            (
                "secret",
                KeyMaterial::KdfSecret {
                    is_hkdf: alg == "HKDF",
                    bytes,
                },
            )
        }
        _ => return Err(not_supported("Unsupported importKey format or algorithm")),
    };

    let id = store(cx)?.borrow_mut().insert(StoredKey {
        extractable,
        usages,
        material,
    })?;
    let obj = JsObject::with_object_proto(cx.intrinsics());
    obj.set(js_string!("id"), JsValue::from(id), false, cx)?;
    obj.set(js_string!("type"), JsString::from(key_type), false, cx)?;
    Ok(obj.into())
}

fn export_key(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let fmt = arg_str(args, 0)?;
    let id = arg_u32(args, 1)?;
    let out = {
        let ks = store(cx)?.borrow();
        let key = ks
            .keys
            .get(&id)
            .ok_or_else(|| invalid_access("Unknown CryptoKey"))?;
        if !key.extractable {
            return Err(invalid_access("CryptoKey is not extractable"));
        }
        match (fmt.as_str(), &key.material) {
            ("raw", KeyMaterial::Hmac { bytes, .. } | KeyMaterial::AesGcm { bytes, .. }) => {
                bytes.clone()
            }
            ("raw", KeyMaterial::EcdsaPublic { raw, .. } | KeyMaterial::Ed25519Public { raw }) => {
                raw.clone()
            }
            (
                "pkcs8",
                KeyMaterial::EcdsaPrivate { pkcs8, .. } | KeyMaterial::Ed25519Private { pkcs8 },
            ) => pkcs8.clone(),
            _ => return Err(not_supported("Unsupported exportKey format for key type")),
        }
    };
    to_array_buffer(&out, cx)
}

fn sign_call(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let alg = arg_str(args, 0)?;
    let param = arg_str(args, 1)?;
    let id = arg_u32(args, 2)?;
    let data = arg_bytes(args, 3, cx)?;

    let sig = {
        let ks = store(cx)?.borrow();
        let key = ks.get(id, USAGE_SIGN)?;
        match (alg.as_str(), &key.material) {
            ("HMAC", KeyMaterial::Hmac { hash, bytes }) => {
                let k = hmac::Key::new(hash.hmac_alg(), bytes);
                hmac::sign(&k, &data).as_ref().to_vec()
            }
            ("ECDSA", KeyMaterial::EcdsaPrivate { curve, pkcs8 }) => {
                if HashAlg::parse(&param)? != curve.required_hash() {
                    return Err(not_supported("Mismatched ECDSA hash for curve"));
                }
                let pair = EcdsaKeyPair::from_pkcs8(curve.signing_alg(), pkcs8, &ks.rng)
                    .map_err(|_| op_error("ECDSA key error"))?;
                pair.sign(&ks.rng, &data)
                    .map_err(|_| op_error("ECDSA sign failed"))?
                    .as_ref()
                    .to_vec()
            }
            ("ED25519", KeyMaterial::Ed25519Private { pkcs8 }) => {
                let pair =
                    Ed25519KeyPair::from_pkcs8(pkcs8).map_err(|_| op_error("Ed25519 key error"))?;
                pair.sign(&data).as_ref().to_vec()
            }
            _ => return Err(invalid_access("Algorithm mismatch for sign")),
        }
    };
    to_array_buffer(&sig, cx)
}

fn verify_call(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let alg = arg_str(args, 0)?;
    let param = arg_str(args, 1)?;
    let id = arg_u32(args, 2)?;
    let sig = arg_bytes(args, 3, cx)?;
    let data = arg_bytes(args, 4, cx)?;

    let ks = store(cx)?.borrow();
    let key = ks.get(id, USAGE_VERIFY)?;
    let ok = match (alg.as_str(), &key.material) {
        ("HMAC", KeyMaterial::Hmac { hash, bytes }) => {
            let k = hmac::Key::new(hash.hmac_alg(), bytes);
            hmac::verify(&k, &data, &sig).is_ok()
        }
        ("ECDSA", KeyMaterial::EcdsaPublic { curve, raw }) => {
            if HashAlg::parse(&param)? != curve.required_hash() {
                return Err(not_supported("Mismatched ECDSA hash for curve"));
            }
            UnparsedPublicKey::new(curve.verify_alg(), raw)
                .verify(&data, &sig)
                .is_ok()
        }
        ("ED25519", KeyMaterial::Ed25519Public { raw }) => UnparsedPublicKey::new(&ED25519, raw)
            .verify(&data, &sig)
            .is_ok(),
        _ => return Err(invalid_access("Algorithm mismatch for verify")),
    };
    Ok(JsValue::from(ok))
}

fn aead_call(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let encrypt = arg_bool(args, 0)?;
    let id = arg_u32(args, 1)?;
    let iv = arg_bytes(args, 2, cx)?;
    let aad = arg_bytes(args, 3, cx)?;
    let mut data = arg_bytes(args, 4, cx)?;
    let tag_bits = arg_u32(args, 5)?;

    if tag_bits != 128 {
        return Err(not_supported("Only 128-bit AES-GCM tag is supported"));
    }
    let nonce_bytes: [u8; 12] = iv
        .try_into()
        .map_err(|_| op_error("AES-GCM IV must be 12 bytes"))?;
    let nonce = Nonce::assume_unique_for_key(nonce_bytes);

    let out = {
        let ks = store(cx)?.borrow();
        let key = ks.get(
            id,
            if encrypt {
                USAGE_ENCRYPT
            } else {
                USAGE_DECRYPT
            },
        )?;
        let KeyMaterial::AesGcm { bits, bytes } = &key.material else {
            return Err(invalid_access("Key is not AES-GCM"));
        };
        let aead_alg = if *bits == 128 {
            &AES_128_GCM
        } else {
            &AES_256_GCM
        };
        let unbound = UnboundKey::new(aead_alg, bytes).map_err(|_| op_error("Invalid AES key"))?;
        let sealing = LessSafeKey::new(unbound);
        if encrypt {
            sealing
                .seal_in_place_append_tag(nonce, Aad::from(&aad), &mut data)
                .map_err(|_| op_error("AES-GCM encryption failed"))?;
            data
        } else {
            let plain = sealing
                .open_in_place(nonce, Aad::from(&aad), &mut data)
                .map_err(|_| op_error("AES-GCM authentication failed"))?;
            plain.to_vec()
        }
    };
    to_array_buffer(&out, cx)
}

fn derive_bits(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let alg = arg_str(args, 0)?;
    let hash = HashAlg::parse(&arg_str(args, 1)?)?;
    let id = arg_u32(args, 2)?;
    let salt = arg_bytes(args, 3, cx)?;
    let info = arg_bytes(args, 4, cx)?;
    let iterations = arg_u32(args, 5)?;
    let bits = arg_u32(args, 6)? as usize;

    if !bits.is_multiple_of(8) || bits / 8 > MAX_BYTES {
        return Err(op_error("Invalid derived bit length"));
    }
    let out_len = bits / 8;

    let mut out = vec![0u8; out_len];
    {
        let ks = store(cx)?.borrow();
        let key = ks.get(id, USAGE_DERIVE_BITS)?;
        let KeyMaterial::KdfSecret { is_hkdf, bytes } = &key.material else {
            return Err(invalid_access("Key is not a KDF base key"));
        };
        match (alg.as_str(), *is_hkdf) {
            ("PBKDF2", false) => {
                let Some(iters) = std::num::NonZeroU32::new(iterations) else {
                    return Err(op_error("PBKDF2 iterations must be >= 1"));
                };
                if iterations > MAX_PBKDF2_ITERATIONS {
                    return Err(op_error("PBKDF2 iterations exceed limit"));
                }
                if out_len > 0 {
                    pbkdf2::derive(hash.pbkdf2_alg(), iters, &salt, bytes, &mut out);
                }
            }
            ("HKDF", true) => {
                if out_len > 0 {
                    let prk = Salt::new(hash.hkdf_alg(), &salt).extract(bytes);
                    let info_slices = [info.as_slice()];
                    let okm = prk
                        .expand(&info_slices, HkdfLen(out_len))
                        .map_err(|_| op_error("HKDF output length exceeded"))?;
                    okm.fill(&mut out)
                        .map_err(|_| op_error("HKDF fill failed"))?;
                }
            }
            _ => return Err(invalid_access("Algorithm mismatch for deriveBits")),
        }
    }
    to_array_buffer(&out, cx)
}
