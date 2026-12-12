use otherwise::{
    tabs::Tab,
    webauthn::{FakeAuthenticator, FakeBehavior},
};
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

fn load(tab: &mut Tab) {
    tab.ensure_renderer(env!("CARGO_BIN_EXE_otherwise").as_ref());
    let start = Instant::now();
    while !tab.poll() {
        assert!(start.elapsed() < Duration::from_secs(8));
        thread::sleep(Duration::from_millis(10));
    }
}

fn serve_script(script: &str, auth: Arc<FakeAuthenticator>) -> (Tab, String) {
    let body = format!("<h1>WebAuthn</h1><p id='out'>pending</p><script>{script}</script>");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        for line in BufReader::new(&stream).lines() {
            if line.unwrap().is_empty() {
                break;
            }
        }
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
    });
    let mut tab = Tab::default();
    tab.set_authenticator(auth);
    let url = format!("http://{addr}/");
    tab.navigate(&url);
    load(&mut tab);
    server.join().unwrap();
    (tab, url)
}

fn wait_text(tab: &mut Tab, expected: &str) {
    let start = Instant::now();
    loop {
        tab.update_layout(480.);
        if tab
            .frame
            .as_ref()
            .is_some_and(|f| f.commands.iter().any(|c| c.text == expected))
        {
            return;
        }
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "did not observe {expected:?}, got {:?}",
            tab.frame.as_ref().map(|f| &f.commands)
        );
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn create_get_and_reject_spoofed_rpid() {
    let (mut tab, url) = serve_script(
        r#"
        const ch = new Uint8Array(32).fill(7);
        const uid = new Uint8Array(8).fill(9);
        (async () => {
            const c = await navigator.credentials.create({
                publicKey: {
                    rp: { name: "Test" },
                    user: { id: uid, name: "u", displayName: "U" },
                    challenge: ch,
                    pubKeyCredParams: [{ type: "public-key", alg: -7 }]
                }
            });
            const cd = JSON.parse(String.fromCharCode(...new Uint8Array(c.response.clientDataJSON)));
            const g = await navigator.credentials.get({
                publicKey: { challenge: ch, allowCredentials: [{ type: "public-key", id: c.rawId }] }
            });
            let spoofed = "";
            try {
                await navigator.credentials.get({ publicKey: { rpId: "evil.com", challenge: ch } });
            } catch (e) { spoofed = e.name; }
            const ok = c.type === "public-key" && g.response.signature.byteLength > 0 && cd.origin && spoofed === "SecurityError";
            document.getElementById("out").textContent = ok ? "verified" : "bad";
        })();
        "#,
        Arc::new(FakeAuthenticator::default()),
    );
    assert!(url.starts_with("http://127.0.0.1:"));
    wait_text(&mut tab, "verified");
}

#[test]
fn user_cancel_rejects_with_not_allowed() {
    let (mut tab, _) = serve_script(
        r#"
        navigator.credentials.get({
            publicKey: { challenge: new Uint8Array(16).fill(1) }
        }).catch(e => {
            document.getElementById("out").textContent = e.name;
        });
        "#,
        Arc::new(FakeAuthenticator {
            behavior: FakeBehavior::UserCancel,
            ..Default::default()
        }),
    );
    wait_text(&mut tab, "NotAllowedError");
}

#[test]
fn navigation_cancels_inflight_and_discards_late_reply() {
    let (mut tab, _) = serve_script(
        r#"
        navigator.credentials.get({
            publicKey: { challenge: new Uint8Array(16).fill(2), timeout: 5000 }
        }).then(() => {
            document.getElementById("out").textContent = "stale-should-not-run";
        });
        "#,
        Arc::new(FakeAuthenticator {
            behavior: FakeBehavior::Delay(Duration::from_millis(800)),
            ..Default::default()
        }),
    );
    let first_doc = tab.document();
    // Wait briefly so the WebAuthnRequest is in flight in the host, then navigate away.
    thread::sleep(Duration::from_millis(80));
    tab.navigate("about:blank");
    assert_ne!(tab.document(), first_doc);
    assert!(tab.frame.is_none());
    thread::sleep(Duration::from_millis(250));
    assert!(!tab.poll());
}
