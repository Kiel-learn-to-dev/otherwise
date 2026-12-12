use otherwise::{renderer::State, tabs::Tab};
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
fn local_history() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let server = thread::spawn(move || {
        for path in ["/start", "/one", "/two", "/one"] {
            let (mut stream, _) = listener.accept().unwrap();
            let mut lines = BufReader::new(&stream).lines();
            assert_eq!(
                lines.next().unwrap().unwrap(),
                format!("GET {path} HTTP/1.1")
            );
            for line in lines {
                if line.unwrap().is_empty() {
                    break;
                }
            }
            if path == "/start" {
                write!(stream,"HTTP/1.1 302 Found\r\nLocation: /one\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
            } else {
                let body = format!("<h1>Sông {path}</h1><p>Trang thử <a href='two'>đọc tiếp</a>");
                write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).unwrap();
            }
        }
    });
    let mut tab = Tab::default();
    tab.navigate(&format!("{base}/start"));
    load(&mut tab);
    assert_eq!(tab.draft, format!("{base}/one"));
    assert_eq!(otherwise::content(&tab).0, "Sông /one");
    tab.save_scroll(91., 120.);
    tab.follow(0);
    load(&mut tab);
    assert_eq!(tab.draft, format!("{base}/two"));
    tab.step(false);
    load(&mut tab);
    assert_eq!(tab.scroll, 91.);
    assert_eq!(tab.draft, format!("{base}/one"));
    server.join().unwrap();
    tab.reload();
    load(&mut tab);
    assert!(matches!(tab.article, Some(State::Network(_))));
    assert_eq!(tab.draft, format!("{base}/one"));
}
#[test]
fn no_sandbox_no_fetch() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut tab = Tab::default();
    tab.navigate(&format!("http://{}", server.local_addr().unwrap()));
    tab.ensure_renderer("missing.exe".as_ref());
    assert!(matches!(tab.article, Some(State::Failed)));
    server.set_nonblocking(true).unwrap();
    assert_eq!(
        server.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}
