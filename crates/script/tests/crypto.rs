use otherwise_script::Realm;

fn eval_string(realm: &mut Realm, script: &str) -> String {
    realm
        .eval(script)
        .unwrap()
        .as_string()
        .unwrap()
        .to_std_string_lossy()
}

#[test]
fn random_and_uuid() {
    let mut realm = Realm::new().unwrap();
    let out = eval_string(
        &mut realm,
        r#"
        const buf = new Uint8Array(32);
        const ret = crypto.getRandomValues(buf);
        const nonZero = buf.some(b => b !== 0);
        const uuid = crypto.randomUUID();
        let oversized = false;
        try { crypto.getRandomValues(new Uint8Array(65537)); } catch { oversized = true; }
        let badType = false;
        try { crypto.getRandomValues(new Float32Array(4)); } catch { badType = true; }
        JSON.stringify({
            same: ret === buf,
            nonZero,
            uuidOk: /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/.test(uuid),
            oversized,
            badType,
        });
        "#,
    );
    assert_eq!(
        out,
        r#"{"same":true,"nonZero":true,"uuidOk":true,"oversized":true,"badType":true}"#
    );
}

#[test]
fn standard_vectors() {
    let mut realm = Realm::new().unwrap();
    realm
        .eval(
            r#"
        const hex = (buf) => Array.from(new Uint8Array(buf), b => b.toString(16).padStart(2, '0')).join('');
        const bytes = (s) => Uint8Array.from(s, c => c.charCodeAt(0));
        globalThis.__out = null;
        (async () => {
            const shaEmpty = hex(await crypto.subtle.digest("SHA-256", new Uint8Array(0)));
            const shaAbc = hex(await crypto.subtle.digest("SHA-256", bytes("abc")));

            const hmacKey = await crypto.subtle.importKey(
                "raw",
                new Uint8Array(20).fill(0x0b),
                { name: "HMAC", hash: "SHA-256" },
                false,
                ["sign", "verify"]
            );
            const hmacSig = await crypto.subtle.sign("HMAC", hmacKey, bytes("Hi There"));
            const hmacOk = await crypto.subtle.verify("HMAC", hmacKey, hmacSig, bytes("Hi There"));

            const aesKey = await crypto.subtle.importKey(
                "raw",
                new Uint8Array(16),
                { name: "AES-GCM" },
                false,
                ["encrypt", "decrypt"]
            );
            const ctEmpty = hex(await crypto.subtle.encrypt(
                { name: "AES-GCM", iv: new Uint8Array(12) },
                aesKey,
                new Uint8Array(0)
            ));
            const ctZeros = await crypto.subtle.encrypt(
                { name: "AES-GCM", iv: new Uint8Array(12) },
                aesKey,
                new Uint8Array(16)
            );
            const ptZeros = hex(await crypto.subtle.decrypt(
                { name: "AES-GCM", iv: new Uint8Array(12) },
                aesKey,
                ctZeros
            ));

            const pbkdf2Key = await crypto.subtle.importKey(
                "raw",
                bytes("password"),
                "PBKDF2",
                false,
                ["deriveBits"]
            );
            const pbkdf2Out = hex(await crypto.subtle.deriveBits(
                { name: "PBKDF2", hash: "SHA-256", salt: bytes("salt"), iterations: 1 },
                pbkdf2Key,
                256
            ));

            const hkdfKey = await crypto.subtle.importKey(
                "raw",
                new Uint8Array(22).fill(0x0b),
                "HKDF",
                false,
                ["deriveBits"]
            );
            const hkdfSalt = Uint8Array.from({ length: 13 }, (_, i) => i);
            const hkdfInfo = Uint8Array.from({ length: 10 }, (_, i) => 0xf0 + i);
            const hkdfOut = hex(await crypto.subtle.deriveBits(
                { name: "HKDF", hash: "SHA-256", salt: hkdfSalt, info: hkdfInfo },
                hkdfKey,
                42 * 8
            ));

            globalThis.__out = JSON.stringify({
                shaEmpty,
                shaAbc,
                hmacHex: hex(hmacSig),
                hmacOk,
                ctEmpty,
                ctZeros: hex(ctZeros),
                ptZeros,
                pbkdf2Out,
                hkdfOut,
            });
        })();
        "#,
        )
        .unwrap();
    let out = eval_string(&mut realm, "globalThis.__out");
    assert_eq!(
        out,
        concat!(
            r#"{"shaEmpty":"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855","#,
            r#""shaAbc":"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad","#,
            r#""hmacHex":"b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7","#,
            r#""hmacOk":true,"#,
            r#""ctEmpty":"58e2fccefa7e3061367f1d57a4e7455a","#,
            r#""ctZeros":"0388dace60b6a392f328c2b971b2fe78ab6e47d42cec13bdf53a67b21257bddf","#,
            r#""ptZeros":"00000000000000000000000000000000","#,
            r#""pbkdf2Out":"120fb6cffcf8b32c43e7225256c4f837a86548c92ccc35480805987cb70be17b","#,
            r#""hkdfOut":"3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf34007208d5b887185865"}"#,
        )
    );
}

#[test]
fn asymmetric_and_negative_checks() {
    let mut realm = Realm::new().unwrap();
    realm
        .eval(
            r#"
        const msg = Uint8Array.from([1, 2, 3, 4, 5]);
        const rejects = async (p) => { try { await p; return false; } catch { return true; } };
        globalThis.__neg = null;
        (async () => {
            const ec = await crypto.subtle.generateKey(
                { name: "ECDSA", namedCurve: "P-256" },
                true,
                ["sign", "verify"]
            );
            const ecSig = new Uint8Array(await crypto.subtle.sign({ name: "ECDSA", hash: "SHA-256" }, ec.privateKey, msg));
            const ecValid = await crypto.subtle.verify({ name: "ECDSA", hash: "SHA-256" }, ec.publicKey, ecSig, msg);
            ecSig[0] ^= 0xff;
            const ecTampered = await crypto.subtle.verify({ name: "ECDSA", hash: "SHA-256" }, ec.publicKey, ecSig, msg);

            const pubRaw = await crypto.subtle.exportKey("raw", ec.publicKey);
            const privPkcs8 = await crypto.subtle.exportKey("pkcs8", ec.privateKey);
            const rePub = await crypto.subtle.importKey("raw", pubRaw, { name: "ECDSA", namedCurve: "P-256" }, true, ["verify"]);
            const rePriv = await crypto.subtle.importKey("pkcs8", privPkcs8, { name: "ECDSA", namedCurve: "P-256" }, false, ["sign"]);
            const ecSig2 = await crypto.subtle.sign({ name: "ECDSA", hash: "SHA-256" }, rePriv, msg);
            const ecReimportedOk = await crypto.subtle.verify({ name: "ECDSA", hash: "SHA-256" }, rePub, ecSig2, msg);

            const ed = await crypto.subtle.generateKey("Ed25519", false, ["sign", "verify"]);
            const edSig = new Uint8Array(await crypto.subtle.sign("Ed25519", ed.privateKey, msg));
            const edValid = await crypto.subtle.verify("Ed25519", ed.publicKey, edSig, msg);

            const aes = await crypto.subtle.generateKey({ name: "AES-GCM", length: 256 }, false, ["encrypt"]);
            const enc = new Uint8Array(await crypto.subtle.encrypt({ name: "AES-GCM", iv: new Uint8Array(12) }, aes, msg));

            const nonExtractableBlocked = await rejects(crypto.subtle.exportKey("pkcs8", rePriv));
            const wrongUsageVerify = await rejects(crypto.subtle.verify({ name: "ECDSA", hash: "SHA-256" }, rePriv, ecSig2, msg));
            const wrongUsageDecrypt = await rejects(crypto.subtle.decrypt({ name: "AES-GCM", iv: new Uint8Array(12) }, aes, enc));
            const aesDec = await crypto.subtle.generateKey({ name: "AES-GCM", length: 256 }, false, ["encrypt", "decrypt"]);
            const ct = new Uint8Array(await crypto.subtle.encrypt({ name: "AES-GCM", iv: new Uint8Array(12) }, aesDec, msg));
            const truncatedAes = await rejects(crypto.subtle.decrypt({ name: "AES-GCM", iv: new Uint8Array(12) }, aesDec, ct.slice(0, 8)));

            globalThis.__neg = JSON.stringify({
                ecValid,
                ecTampered,
                ecReimportedOk,
                edValid,
                nonExtractableBlocked,
                wrongUsageVerify,
                wrongUsageDecrypt,
                truncatedAes,
            });
        })();
        "#,
        )
        .unwrap();
    let out = eval_string(&mut realm, "globalThis.__neg");
    assert_eq!(
        out,
        r#"{"ecValid":true,"ecTampered":false,"ecReimportedOk":true,"edValid":true,"nonExtractableBlocked":true,"wrongUsageVerify":true,"wrongUsageDecrypt":true,"truncatedAes":true}"#
    );
}
