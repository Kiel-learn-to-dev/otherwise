use otherwise::tabs::Tab;
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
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

#[test]
fn sandboxed_media_reports_active_and_paused_to_host() {
    let body = concat!(
        "<h1>Nhạc</h1><p id='status'>init</p><video id='p'></video><script>",
        "const v = document.getElementById('p');",
        "const ms = new MediaSource();",
        "v.src = URL.createObjectURL(ms);",
        "const sb = ms.addSourceBuffer('audio/mp4');",
        "sb.appendBuffer(new Uint8Array(128), 0, 10);",
        "v.play();",
        "document.getElementById('status').textContent = 'playing';",
        "setTimeout(() => { v.pause(); document.getElementById('status').textContent = 'paused'; }, 250);",
        "</script>"
    );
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
    tab.navigate(&format!("http://{addr}/"));
    load(&mut tab);
    server.join().unwrap();

    let start = Instant::now();
    let mut saw_playing = false;
    let mut saw_paused = false;
    while start.elapsed() < Duration::from_secs(5) {
        tab.update_layout(480.);
        if tab.media_active() {
            saw_playing = true;
        } else if saw_playing
            && tab
                .frame
                .as_ref()
                .is_some_and(|f| f.commands.iter().any(|c| c.text == "paused"))
        {
            saw_paused = true;
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    assert!(saw_playing, "host should observe media_active == true");
    assert!(
        saw_paused,
        "host should observe media_active == false after pause"
    );
}
