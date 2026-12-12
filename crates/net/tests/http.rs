use otherwise_net::{Broker, Error};
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    thread,
};

fn server(replies: Vec<String>) -> (String, thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/start", listener.local_addr().unwrap());
    let task = thread::spawn(move || {
        let mut requests = vec![];
        for reply in replies {
            let (mut stream, _) = listener.accept().unwrap();
            let mut input = BufReader::new(&stream);
            let mut line = String::new();
            input.read_line(&mut line).unwrap();
            requests.push(line);
            for line in input.lines() {
                if line.unwrap().is_empty() {
                    break;
                }
            }
            write!(stream, "HTTP/1.1 {reply}").unwrap();
        }
        requests
    });
    (url, task)
}
fn redirect(to: &str) -> String {
    format!("302 Found\r\nLocation: {to}\r\nConnection: close\r\nContent-Length: 0\r\n\r\n")
}
fn ok(body: &str) -> String {
    format!(
        "200 OK\r\nContent-Type: text/html; charset=UTF-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

#[test]
fn every_hop_is_filtered() {
    let (url, server) = server(vec![
        redirect("/next"),
        redirect("https://example.org/?secret"),
    ]);
    assert_eq!(Broker::new().get(&url).unwrap_err(), Error::Denied);
    assert_eq!(server.join().unwrap().len(), 2);
}

#[test]
fn redirect_and_reload_use_only_get() {
    let (url, server) = server(vec![redirect("/article"), ok("Bến đò"), ok("Bến đò")]);
    let broker = Broker::new();
    let page = broker.get(&url).unwrap();
    assert_eq!(page.html, "Bến đò");
    assert!(page.address.ends_with("/article"));
    assert_eq!(broker.get(&page.address).unwrap().html, page.html);
    assert_eq!(
        server.join().unwrap(),
        [
            "GET /start HTTP/1.1\r\n",
            "GET /article HTTP/1.1\r\n",
            "GET /article HTTP/1.1\r\n"
        ]
    );
}
#[test]
fn no_prefetch_or_credentials() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let broker = Broker::new();
    assert_eq!(
        broker
            .get(&format!("http://user:secret@{addr}/"))
            .unwrap_err(),
        Error::Denied
    );
    listener.set_nonblocking(true).unwrap();
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}
#[test]
fn body_limit() {
    let (url, server) = server(vec![ok(&"x".repeat(65537))]);
    assert!(Broker::new().get(&url).is_err());
    server.join().unwrap();
}

#[test]
fn module_paths_and_redirects() {
    let broker = Broker::new();
    for path in [
        "../other.js",
        "/absolute.js",
        "http://127.0.0.1/",
        "%2E%2E/escape",
        "file:a",
    ] {
        assert_eq!(
            broker.module("http://127.0.0.1/site/index", path, || true),
            Err(Error::Denied)
        );
    }
    let (url, t) = server(vec![redirect("https://example.org/other.js")]);
    assert_eq!(
        broker.module(&url, "redirect.js", || true),
        Err(Error::Denied)
    );
    assert_eq!(t.join().unwrap().len(), 1);
    let (url, t) = server(vec![ok("<p>not a module")]);
    assert_eq!(broker.module(&url, "text.js", || true), Err(Error::Denied));
    t.join().unwrap();
}

#[test]
fn block_before_connect_and_after_redirect() {
    let target = TcpListener::bind("127.0.0.1:0").unwrap();
    let denied = format!("http://{}/ads.js", target.local_addr().unwrap());
    let (url, served) = server(vec![redirect(&denied), ok("kept")]);
    let broker = Broker::new().with_filters(otherwise_net::filters::Filters::parse(
        "/ads.js$document,script",
    ));
    assert_eq!(broker.get(&url).unwrap_err(), Error::Blocked);
    assert_eq!(
        broker.module(&denied, "ads.js", || true).unwrap_err(),
        Error::Blocked
    );
    assert_eq!(broker.get(&url).unwrap().html, "kept");
    assert_eq!(served.join().unwrap().len(), 2);
    target.set_nonblocking(true).unwrap();
    assert_eq!(
        target.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}

#[test]
fn reversible_exceptions() {
    let (url, served) = server(vec![ok("allowed")]);
    let broker = Broker::new().with_filters(otherwise_net::filters::Filters::parse(
        "/start$document\n##.ad",
    ));
    assert_eq!(broker.get(&url).unwrap_err(), Error::Blocked);
    broker.toggle_exception(&url);
    assert!(broker.exempt("http://127.0.0.1:81/other"));
    assert!(!broker.exempt("https://example.com"));
    assert!(broker.get(&url).unwrap().cosmetics.is_empty());
    broker.toggle_exception(&url);
    assert_eq!(broker.get(&url).unwrap_err(), Error::Blocked);
    assert_eq!(served.join().unwrap().len(), 1);
    broker.toggle_exception("https://example.com");
    assert!(broker.exempt("https://example.com/x"));
    assert!(!broker.exempt("https://other.example.com"));
    assert!(!broker.exempt(&url));
}
