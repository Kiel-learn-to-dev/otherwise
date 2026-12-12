((native) => {
  for (const k of Object.keys(native)) delete globalThis[k];

  const MAX_BYTES = 65536;
  const USAGE_BITS = {
    sign: 1,
    verify: 2,
    encrypt: 4,
    decrypt: 8,
    deriveBits: 16,
  };
  const BIT_NAMES = [
    [1, "sign"],
    [2, "verify"],
    [4, "encrypt"],
    [8, "decrypt"],
    [16, "deriveBits"],
  ];
  const INT_VIEWS = new Set([
    Int8Array,
    Uint8Array,
    Uint8ClampedArray,
    Int16Array,
    Uint16Array,
    Int32Array,
    Uint32Array,
    BigInt64Array,
    BigUint64Array,
  ]);

  const keyIds = new WeakMap();

  function domError(message, name) {
    return Object.assign(new Error(message), { name });
  }

  function asBytes(input) {
    let view;
    if (input instanceof ArrayBuffer) {
      view = new Uint8Array(input);
    } else if (ArrayBuffer.isView(input)) {
      view = new Uint8Array(input.buffer, input.byteOffset, input.byteLength);
    } else {
      throw new TypeError("Expected BufferSource");
    }
    if (view.byteLength > MAX_BYTES) {
      throw domError("Input exceeds 65536 byte limit", "OperationError");
    }
    return new Uint8Array(view);
  }

  function normAlg(alg) {
    if (typeof alg === "string") return { name: alg };
    if (alg && typeof alg === "object" && typeof alg.name === "string") {
      return alg;
    }
    throw new TypeError("Invalid algorithm");
  }

  function normHash(hash) {
    const h = normAlg(hash).name.toUpperCase();
    if (h === "SHA-256" || h === "SHA-384" || h === "SHA-512") return h;
    throw domError(`Unsupported digest: ${h}`, "NotSupportedError");
  }

  function usagesToMask(usages) {
    if (!Array.isArray(usages)) throw new TypeError("Invalid keyUsages");
    let mask = 0;
    for (const u of usages) {
      const bit = USAGE_BITS[u];
      if (!bit) throw domError(`Unsupported key usage: ${u}`, "SyntaxError");
      mask |= bit;
    }
    return mask;
  }

  function maskToUsages(mask) {
    const out = [];
    for (const [bit, name] of BIT_NAMES) {
      if (mask & bit) out.push(name);
    }
    return Object.freeze(out);
  }

  function keyId(key) {
    if (!(key instanceof CryptoKey) || !keyIds.has(key)) {
      throw new TypeError("Invalid CryptoKey");
    }
    return keyIds.get(key);
  }

  class CryptoKey {
    constructor(token, id, type, extractable, algorithm, usagesMask) {
      if (token !== keyIds) throw new TypeError("Illegal constructor");
      keyIds.set(this, id);
      Object.defineProperties(this, {
        type: { value: type, enumerable: true },
        extractable: { value: Boolean(extractable), enumerable: true },
        algorithm: { value: Object.freeze(algorithm), enumerable: true },
        usages: { value: maskToUsages(usagesMask), enumerable: true },
      });
    }
  }

  function makeAlgObject(alg) {
    const name = normAlg(alg).name.toUpperCase();
    if (name === "HMAC") {
      const hash = normHash(alg.hash);
      const length = alg.length === undefined ? (hash === "SHA-256" ? 512 : 1024) : Number(alg.length);
      return { name: "HMAC", hash: Object.freeze({ name: hash }), length };
    }
    if (name === "AES-GCM") {
      return { name: "AES-GCM", length: Number(alg.length) };
    }
    if (name === "ECDSA") {
      return { name: "ECDSA", namedCurve: String(alg.namedCurve) };
    }
    if (name === "ED25519") {
      return { name: "Ed25519" };
    }
    if (name === "PBKDF2" || name === "HKDF") {
      return { name };
    }
    throw domError(`Unsupported algorithm: ${name}`, "NotSupportedError");
  }

  const subtle = {
    async digest(algorithm, data) {
      const name = normHash(algorithm);
      return native.__crypto_digest(name, asBytes(data));
    },

    async generateKey(algorithm, extractable, keyUsages) {
      const a = normAlg(algorithm);
      const name = a.name.toUpperCase();
      const mask = usagesToMask(keyUsages);
      if (name === "HMAC") {
        const hash = normHash(a.hash);
        const bits = a.length === undefined ? 0 : Number(a.length);
        const res = native.__crypto_gen("HMAC", hash, bits, Boolean(extractable), mask);
        return new CryptoKey(
          keyIds,
          res.id,
          "secret",
          extractable,
          { name: "HMAC", hash: Object.freeze({ name: hash }), length: res.bits },
          res.usages,
        );
      }
      if (name === "AES-GCM") {
        const bits = Number(a.length);
        const res = native.__crypto_gen("AES-GCM", "", bits, Boolean(extractable), mask);
        return new CryptoKey(
          keyIds,
          res.id,
          "secret",
          extractable,
          { name: "AES-GCM", length: res.bits },
          res.usages,
        );
      }
      if (name === "ECDSA") {
        const curve = String(a.namedCurve ?? "");
        const res = native.__crypto_gen("ECDSA", curve, 0, Boolean(extractable), mask);
        return {
          publicKey: new CryptoKey(
            keyIds,
            res.publicId,
            "public",
            true,
            { name: "ECDSA", namedCurve: curve },
            res.publicUsages,
          ),
          privateKey: new CryptoKey(
            keyIds,
            res.privateId,
            "private",
            extractable,
            { name: "ECDSA", namedCurve: curve },
            res.privateUsages,
          ),
        };
      }
      if (name === "ED25519") {
        const res = native.__crypto_gen("ED25519", "", 0, Boolean(extractable), mask);
        return {
          publicKey: new CryptoKey(
            keyIds,
            res.publicId,
            "public",
            true,
            { name: "Ed25519" },
            res.publicUsages,
          ),
          privateKey: new CryptoKey(
            keyIds,
            res.privateId,
            "private",
            extractable,
            { name: "Ed25519" },
            res.privateUsages,
          ),
        };
      }
      throw domError(`Unsupported algorithm: ${name}`, "NotSupportedError");
    },

    async importKey(format, keyData, algorithm, extractable, keyUsages) {
      const fmt = String(format);
      const a = normAlg(algorithm);
      const name = a.name.toUpperCase();
      const mask = usagesToMask(keyUsages);
      const bytes = asBytes(keyData);
      let param = "";
      if (name === "HMAC") param = normHash(a.hash);
      else if (name === "ECDSA") param = String(a.namedCurve ?? "");
      const res = native.__crypto_import(fmt, bytes, name, param, Boolean(extractable), mask);
      const algObj = makeAlgObject(
        name === "AES-GCM" ? { name: "AES-GCM", length: bytes.byteLength * 8 } :
        name === "HMAC" ? { name: "HMAC", hash: param, length: bytes.byteLength * 8 } :
        a,
      );
      return new CryptoKey(keyIds, res.id, res.type, extractable, algObj, mask);
    },

    async exportKey(format, key) {
      const id = keyId(key);
      return native.__crypto_export(String(format), id);
    },

    async sign(algorithm, key, data) {
      const id = keyId(key);
      const a = normAlg(algorithm);
      const name = a.name.toUpperCase();
      const param = name === "ECDSA" ? normHash(a.hash) : "";
      return native.__crypto_sign(name, param, id, asBytes(data));
    },

    async verify(algorithm, key, signature, data) {
      const id = keyId(key);
      const a = normAlg(algorithm);
      const name = a.name.toUpperCase();
      const param = name === "ECDSA" ? normHash(a.hash) : "";
      return native.__crypto_verify(name, param, id, asBytes(signature), asBytes(data));
    },

    async encrypt(algorithm, key, data) {
      const id = keyId(key);
      const a = normAlg(algorithm);
      if (a.name.toUpperCase() !== "AES-GCM") {
        throw domError("Unsupported encrypt algorithm", "NotSupportedError");
      }
      const iv = asBytes(a.iv);
      const aad = a.additionalData === undefined ? new Uint8Array(0) : asBytes(a.additionalData);
      const tagLen = a.tagLength === undefined ? 128 : Number(a.tagLength);
      return native.__crypto_aead(true, id, iv, aad, asBytes(data), tagLen);
    },

    async decrypt(algorithm, key, data) {
      const id = keyId(key);
      const a = normAlg(algorithm);
      if (a.name.toUpperCase() !== "AES-GCM") {
        throw domError("Unsupported decrypt algorithm", "NotSupportedError");
      }
      const iv = asBytes(a.iv);
      const aad = a.additionalData === undefined ? new Uint8Array(0) : asBytes(a.additionalData);
      const tagLen = a.tagLength === undefined ? 128 : Number(a.tagLength);
      return native.__crypto_aead(false, id, iv, aad, asBytes(data), tagLen);
    },

    async deriveBits(algorithm, baseKey, length) {
      const id = keyId(baseKey);
      const a = normAlg(algorithm);
      const name = a.name.toUpperCase();
      const hash = normHash(a.hash);
      const salt = asBytes(a.salt);
      const info = a.info === undefined ? new Uint8Array(0) : asBytes(a.info);
      const iterations = a.iterations === undefined ? 0 : Number(a.iterations);
      return native.__crypto_derive(name, hash, id, salt, info, iterations, Number(length));
    },
  };

  const crypto = {
    getRandomValues(typedArray) {
      if (!typedArray || !INT_VIEWS.has(typedArray.constructor)) {
        throw domError("Expected integer TypedArray", "TypeMismatchError");
      }
      if (typedArray.byteLength > MAX_BYTES) {
        throw domError("Quota exceeded in getRandomValues", "QuotaExceededError");
      }
      native.__crypto_random(typedArray);
      return typedArray;
    },
    randomUUID() {
      return native.__crypto_uuid();
    },
    subtle,
  };

  Object.defineProperties(globalThis, {
    CryptoKey: { value: CryptoKey, configurable: true },
    crypto: { value: Object.freeze(crypto), configurable: true },
  });
})({
  __crypto_random: globalThis.__crypto_random,
  __crypto_uuid: globalThis.__crypto_uuid,
  __crypto_digest: globalThis.__crypto_digest,
  __crypto_gen: globalThis.__crypto_gen,
  __crypto_import: globalThis.__crypto_import,
  __crypto_export: globalThis.__crypto_export,
  __crypto_sign: globalThis.__crypto_sign,
  __crypto_verify: globalThis.__crypto_verify,
  __crypto_aead: globalThis.__crypto_aead,
  __crypto_derive: globalThis.__crypto_derive,
});
