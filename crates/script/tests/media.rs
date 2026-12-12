use otherwise_script::Realm;
use std::time::{Duration, Instant};

#[test]
fn mse_playback_seek_hidden_and_quota() {
    let mut realm = Realm::new().unwrap();
    let doc = engine::parse("<h1>Media</h1><video id='v'></video>").unwrap();
    realm.attach(doc).unwrap();
    realm
        .eval(
            r#"
        const v = document.getElementById('v');
        const ms = new MediaSource();
        const url = URL.createObjectURL(ms);
        v.src = url;
        const sb = ms.addSourceBuffer('audio/mp4; codecs="mp4a.40.2"');
        sb.appendBuffer(new Uint8Array(64), 0, 5);
        globalThis.__v = v;
        globalThis.__ms = ms;
        globalThis.__sb = sb;
        v.play();
        "#,
        )
        .unwrap();
    assert!(realm.media_active());
    let now = Instant::now() + Duration::from_millis(500);
    realm.tick(now).unwrap();
    let t = realm.eval("__v.currentTime").unwrap().as_number().unwrap();
    assert!(t >= 0.4, "expected currentTime >= 0.4, got {t}");

    // Hidden video continues audio playback.
    realm.eval("__v.setHidden(true)").unwrap();
    realm.tick(now + Duration::from_millis(500)).unwrap();
    let t2 = realm.eval("__v.currentTime").unwrap().as_number().unwrap();
    assert!(t2 > t);
    assert!(realm.media_active());

    // Seek, pause, endOfStream, and negative checks.
    realm
        .eval("__v.currentTime = 0.2; __v.pause(); __ms.endOfStream();")
        .unwrap();
    assert!(!realm.media_active());
    assert_eq!(
        realm
            .eval("__ms.readyState")
            .unwrap()
            .as_string()
            .unwrap()
            .to_std_string_lossy(),
        "ended"
    );
    assert_eq!(
        realm
            .eval("__v.buffered.end(0)")
            .unwrap()
            .as_number()
            .unwrap(),
        5.0
    );
    assert!(realm.eval("__ms.addSourceBuffer('text/plain')").is_err());
}
