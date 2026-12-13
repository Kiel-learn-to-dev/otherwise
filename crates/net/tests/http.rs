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
        redirect("http://example.org/?secret"),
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
fn declared_latin1_documents_are_decoded() {
    // 0xF2 is "ò" in ISO-8859-1 and invalid as UTF-8 on its own.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    let task = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        for line in BufReader::new(&stream).lines() {
            if line.unwrap().is_empty() {
                break;
            }
        }
        let body = [b'l', 0xf2, b'n', b'g'];
        let head = "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=ISO-8859-1\r\nContent-Length: 4\r\nConnection: close\r\n\r\n";
        stream.write_all(head.as_bytes()).unwrap();
        stream.write_all(&body).unwrap();
    });
    assert_eq!(Broker::new().get(&url).unwrap().html, "l\u{f2}ng");
    task.join().unwrap();
}

#[test]
fn body_limit() {
    let complete = "x".repeat(1 << 20) + "<p>Hết trang</p>";
    let (url, task) = server(vec![ok(&complete)]);
    assert_eq!(Broker::new().get(&url).unwrap().html, complete);
    task.join().unwrap();
    let big = "x".repeat(otherwise_net::MAX_DOCUMENT + 1);
    let (url, server) = server(vec![ok(&big)]);
    assert_eq!(Broker::new().get(&url).unwrap_err(), Error::Body);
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

#[test]
fn redirect_sends_only_matching_cookies() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/start", listener.local_addr().unwrap());
    let service = thread::spawn(move || {
        let mut counts = vec![];
        for response in [redirect("/next/page").replacen("Location:", "Set-Cookie: a=test; HttpOnly; Path=/next\r\nSet-Cookie: b=test; Secure\r\nSet-Cookie: c=test; Domain=example.com\r\nSet-Cookie: d=test; Max-Age=0\r\nLocation:",1),ok("done"),ok("other")]{
     let (mut socket,_)=listener.accept().unwrap();
     let mut found=0;
     for line in BufReader::new(&socket).lines(){
        let line=line.unwrap();
        if line.is_empty(){break}
        if line.to_ascii_lowercase().starts_with("cookie:"){
           assert!(line.ends_with("a=test") && !line.contains(';'));
           found+=1;
        }
     }
     counts.push(found);
     write!(socket,"HTTP/1.1 {response}").unwrap();
   }
        counts
    });
    let broker = Broker::new();
    broker.get(&url).unwrap();
    broker.get(&url).unwrap();
    assert_eq!(service.join().unwrap(), [0, 1, 0]);
}

#[test]
fn fetch_policy() {
    let (base, seen) = server(vec![ok("yes"), redirect("/again"), ok("end")]);
    let broker = Broker::new();
    let other = TcpListener::bind("127.0.0.1:0").unwrap();
    let bad = format!("http://{}/private", other.local_addr().unwrap());
    assert!(broker.request(&base, &bad, None, || true).is_err());
    assert!(broker.request(&base, "/cancel", None, || false).is_err());
    assert!(
        broker
            .request(&base, "/too-big", Some(&"a".repeat(65537)), || true)
            .is_err()
    );
    other.set_nonblocking(true).unwrap();
    assert_eq!(
        other.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    let response = broker.request(&base, "./query", None, || true).unwrap();
    assert_eq!((response.status, response.body), (200, "yes".into()));
    assert!(broker.request(&base, "/submit", Some(""), || true).is_err());
    broker.request(&base, "/finish", None, || true).unwrap();
    assert_eq!(
        seen.join().unwrap(),
        [
            "GET /query HTTP/1.1\r\n",
            "POST /submit HTTP/1.1\r\n",
            "GET /finish HTTP/1.1\r\n"
        ]
    );
}

#[test]
fn cors_preflight_and_credential_checks() {
    use otherwise_net::Credentials;
    let base = "http://127.0.0.1:8000/page";
    let permit = "Access-Control-Allow-Origin: http://127.0.0.1:8000\r\nAccess-Control-Allow-Methods: GET, POST\r\n";
    let allow = |body: &str| ok(body).replace("Content-Type:", &format!("{permit}Content-Type:"));
    let (target, seen) = server(vec![
        ok("opened"),
        allow(""),
        allow("read"),
        allow(""),
        ok("private"),
        allow(""),
    ]);
    let broker = Broker::new();
    broker.get(&target).unwrap();
    assert_eq!(
        broker
            .cors(base, &target, None, Credentials::Omit, || true)
            .unwrap()
            .body,
        "read"
    );
    assert!(
        broker
            .cors(base, &target, None, Credentials::SameOrigin, || true)
            .is_err()
    );
    assert!(
        broker
            .cors(base, &target, Some("private"), Credentials::Include, || {
                true
            })
            .is_err()
    );
    assert_eq!(
        seen.join()
            .unwrap()
            .iter()
            .map(|l| l.split_once(' ').unwrap().0)
            .collect::<Vec<_>>(),
        ["GET", "OPTIONS", "GET", "OPTIONS", "GET", "OPTIONS"]
    );
}

#[test]
fn public_navigation_is_not_a_subresource_grant() {
    let base="https://example.com/articles/";
    assert_eq!(otherwise_net::navigation_target(base,"../next").as_deref(),Some("https://example.com/next"));
    assert_eq!(otherwise_net::navigation_target(base,"//news.example.org/").as_deref(),Some("https://news.example.org/"));
    assert!(otherwise_net::resolve_link(base,"//news.example.org/").is_none());
    for target in ["javascript:alert(1)","file:///private","https://127.0.0.1/","http://127.0.0.1/","https://user@example.com/"] {
        assert!(otherwise_net::navigation_target(base,target).is_none());
    }
}
