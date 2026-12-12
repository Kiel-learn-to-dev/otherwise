((start, schedule) => {
  delete globalThis.__webauthn;
  const pending = new Map();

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
    if (view.byteLength > 4096) {
      throw domError("Buffer exceeds limit", "RangeError");
    }
    return view;
  }

  function toB64Url(input) {
    const bytes = asBytes(input);
    let bin = "";
    for (let i = 0; i < bytes.length; i++) bin += String.fromCharCode(bytes[i]);
    return btoa(bin).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/g, "");
  }

  function fromB64Url(str) {
    const pad = str.length % 4 === 0 ? "" : "=".repeat(4 - (str.length % 4));
    const b64 = str.replace(/-/g, "+").replace(/_/g, "/") + pad;
    const bin = atob(b64);
    const out = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
    return out.buffer;
  }

  function btoa(str) {
    const chars = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let out = "";
    for (let i = 0; i < str.length; i += 3) {
      const a = str.charCodeAt(i);
      const b = i + 1 < str.length ? str.charCodeAt(i + 1) : 0;
      const c = i + 2 < str.length ? str.charCodeAt(i + 2) : 0;
      const n = (a << 16) | (b << 8) | c;
      out += chars[(n >> 18) & 63];
      out += chars[(n >> 12) & 63];
      out += i + 1 < str.length ? chars[(n >> 6) & 63] : "=";
      out += i + 2 < str.length ? chars[n & 63] : "=";
    }
    return out;
  }

  function atob(str) {
    const chars = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    const clean = str.replace(/=+$/g, "");
    let out = "";
    for (let i = 0; i < clean.length; i += 4) {
      const a = chars.indexOf(clean[i]);
      const b = chars.indexOf(clean[i + 1]);
      const c = i + 2 < clean.length ? chars.indexOf(clean[i + 2]) : -1;
      const d = i + 3 < clean.length ? chars.indexOf(clean[i + 3]) : -1;
      if (a < 0 || b < 0) throw new Error("Invalid base64");
      out += String.fromCharCode((a << 2) | (b >> 4));
      if (c >= 0) out += String.fromCharCode(((b & 15) << 4) | (c >> 2));
      if (d >= 0) out += String.fromCharCode(((c & 3) << 6) | d);
    }
    return out;
  }

  function mapDescriptors(list) {
    if (!Array.isArray(list)) return [];
    if (list.length > 32) throw domError("Too many credential descriptors", "NotAllowedError");
    return list.map((item) => ({
      type: String(item?.type ?? "public-key"),
      id: toB64Url(item.id),
    }));
  }

  function dispatch(payload, signal) {
    return new Promise((resolve, reject) => {
      if (signal?.aborted) {
        reject(signal.reason ?? domError("Aborted", "AbortError"));
        return;
      }
      const json = JSON.stringify(payload);
      if (json.length > 14000) {
        reject(domError("WebAuthn request too large", "RangeError"));
        return;
      }
      let id;
      const abort = () => {
        if (id !== undefined) pending.delete(id);
        reject(signal.reason ?? domError("Aborted", "AbortError"));
      };
      if (signal) signal.addEventListener("abort", abort, { once: true });
      schedule(() => {
        if (signal?.aborted) return;
        try {
          id = start(json);
          pending.set(id, { resolve, reject, signal, abort });
        } catch (e) {
          if (signal) signal.removeEventListener("abort", abort);
          reject(e);
        }
      }, 0);
    });
  }

  class PublicKeyCredential {
    constructor(data) {
      this.id = data.id;
      this.rawId = fromB64Url(data.id);
      this.type = "public-key";
      this.authenticatorAttachment = data.authenticatorAttachment ?? null;
      if (data.op === "create") {
        this.response = {
          clientDataJSON: fromB64Url(data.clientDataJSON),
          attestationObject: fromB64Url(data.attestationObject),
          getTransports: () => Array.isArray(data.transports) ? [...data.transports] : ["internal"],
        };
      } else {
        this.response = {
          clientDataJSON: fromB64Url(data.clientDataJSON),
          authenticatorData: fromB64Url(data.authenticatorData),
          signature: fromB64Url(data.signature),
          userHandle: data.userHandle ? fromB64Url(data.userHandle) : null,
        };
      }
    }
    getClientExtensionResults() {
      return {};
    }
    static async isUserVerifyingPlatformAuthenticatorAvailable() {
      return true;
    }
  }

  const credentials = {
    async create(options) {
      const pk = options?.publicKey;
      if (!pk || typeof pk !== "object") {
        throw domError("Missing publicKey options", "NotSupportedError");
      }
      const payload = {
        op: "create",
        rp: {
          id: pk.rp?.id === undefined ? null : String(pk.rp.id),
          name: String(pk.rp?.name ?? ""),
        },
        user: {
          id: toB64Url(pk.user?.id),
          name: String(pk.user?.name ?? ""),
          displayName: String(pk.user?.displayName ?? ""),
        },
        challenge: toB64Url(pk.challenge),
        pubKeyCredParams: Array.isArray(pk.pubKeyCredParams)
          ? pk.pubKeyCredParams.slice(0, 16).map((p) => ({
              type: String(p?.type ?? "public-key"),
              alg: Number(p?.alg),
            }))
          : [],
        timeout: pk.timeout === undefined ? null : Number(pk.timeout),
        excludeCredentials: mapDescriptors(pk.excludeCredentials),
        authenticatorSelection: pk.authenticatorSelection
          ? {
              residentKey: pk.authenticatorSelection.residentKey ?? null,
              userVerification: pk.authenticatorSelection.userVerification ?? null,
              authenticatorAttachment: pk.authenticatorSelection.authenticatorAttachment ?? null,
            }
          : null,
        attestation: pk.attestation ? String(pk.attestation) : "none",
      };
      return dispatch(payload, options?.signal);
    },

    async get(options) {
      const pk = options?.publicKey;
      if (!pk || typeof pk !== "object") {
        throw domError("Missing publicKey options", "NotSupportedError");
      }
      const payload = {
        op: "get",
        rpId: pk.rpId === undefined ? null : String(pk.rpId),
        challenge: toB64Url(pk.challenge),
        timeout: pk.timeout === undefined ? null : Number(pk.timeout),
        allowCredentials: mapDescriptors(pk.allowCredentials),
        userVerification: pk.userVerification ? String(pk.userVerification) : null,
      };
      return dispatch(payload, options?.signal);
    },
  };

  const nav = globalThis.navigator && typeof globalThis.navigator === "object"
    ? globalThis.navigator
    : {};
  Object.defineProperty(nav, "credentials", { value: Object.freeze(credentials), enumerable: true });
  Object.defineProperties(globalThis, {
    navigator: { value: nav, configurable: true },
    PublicKeyCredential: { value: PublicKeyCredential, configurable: true },
  });

  return (id, ok, payloadJson) => {
    const task = pending.get(id);
    if (!task) return;
    pending.delete(id);
    if (task.signal) task.signal.removeEventListener("abort", task.abort);
    try {
      const data = JSON.parse(payloadJson);
      if (ok) {
        task.resolve(new PublicKeyCredential(data));
      } else {
        task.reject(domError(data.message ?? "WebAuthn failed", data.name ?? "NotAllowedError"));
      }
    } catch (e) {
      task.reject(e);
    }
  };
})(globalThis.__webauthn, globalThis.setTimeout);
