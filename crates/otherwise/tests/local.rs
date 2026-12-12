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

fn scripted(policy: &'static str, script: &str) -> Tab {
    let script = script.to_owned();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        for line in BufReader::new(&stream).lines() {
            if line.unwrap().is_empty() {
                break;
            }
        }
        let body = format!("<h1>Thử</h1><p id='msg'>ban đầu</p><script>{script}</script>");
        write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\n{policy}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).unwrap();
    });
    let mut tab = Tab::default();
    tab.navigate(&format!("http://{addr}/"));
    load(&mut tab);
    server.join().unwrap();
    tab
}
#[test]
fn promises_and_timer_repaint_without_resize() {
    let mut tab = scripted(
        "",
        "const n=document.getElementById('msg'); Promise.resolve().then(()=>n.textContent='xong');setTimeout(()=>{sessionStorage.setItem('timer','hẹn giờ');n.textContent=sessionStorage.getItem('timer')},400)",
    );
    assert_eq!(otherwise::content(&tab).1, "xong");
    let start = Instant::now();
    loop {
        tab.update_layout(420.);
        if tab
            .frame
            .as_ref()
            .is_some_and(|f| f.commands.iter().any(|c| c.text == "hẹn giờ"))
        {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(5));
        thread::sleep(Duration::from_millis(25));
    }
    tab.navigate("about:blank");
    assert!(tab.frame.is_none());
}
#[test]
fn restrictive_csp_blocks_scripts() {
    let tab = scripted(
        "Content-Security-Policy: script-src 'none'\r\n",
        "document.getElementById('msg').textContent='sai'",
    );
    assert_eq!(otherwise::content(&tab).1, "ban đầu");
}
#[test]
fn runaway_script_fails_only_its_tab() {
    let tab = scripted("", "while(true){}");
    assert!(matches!(tab.article, Some(State::Failed)));
    let good = scripted("", "document.getElementById('msg').textContent='đọc được'");
    assert_eq!(otherwise::content(&good).1, "đọc được");
}

#[test]
#[ignore = "use tests/compat.ps1 to fetch the pinned upstream sources"]
fn upstream() {
    let source = std::env::var("OTHERWISE_TEST_JS").unwrap();
    assert!(!source.to_lowercase().contains("</script"));
    let script = format!(
        r#"
 "use strict";
 const output=document.getElementById('msg');
 const Test262Error=Error;
 function assert_equals(a,b){{if(!Object.is(a,b)) throw new Error('different values')}}
 function assert_true(v){{assert_equals(v,true)}}
 function assert_false(v){{assert_equals(v,false)}}
 const assert={{sameValue:assert_equals}};
 let passed=0;
 function test(f){{ f();output.textContent=String(++passed); }}
 function $DONE(err){{if(err!==undefined)throw err;output.textContent=String(++passed)}}
 {source}
 "#
    );
    let tab = scripted("", &script);
    assert_eq!(
        otherwise::content(&tab).1,
        std::env::var("OTHERWISE_EXPECT_COUNT").unwrap()
    );
}

#[test]
fn module_from_page_directory() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = server.local_addr().unwrap();
    let task = thread::spawn(move || {
        server.set_nonblocking(true).unwrap();
        let start = Instant::now();
        for (path, mime, body) in [
            (
                "/site/home",
                "text/html",
                "<h1>Sông</h1><p id='msg'>old</p><script type=module>import {text} from './data.js';document.getElementById('msg').textContent=text</script>",
            ),
            (
                "/site/data.js",
                "text/javascript",
                "export const text='đã tải';",
            ),
        ] {
            let mut stream = loop {
                if let Ok((s, _)) = server.accept() {
                    break s;
                }
                assert!(start.elapsed() < Duration::from_secs(5));
                thread::sleep(Duration::from_millis(10));
            };
            stream.set_nonblocking(false).unwrap();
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
            write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).unwrap();
        }
    });
    let mut tab = Tab::default();
    tab.navigate(&format!("http://{addr}/site/home"));
    load(&mut tab);
    assert_eq!(otherwise::content(&tab).1, "đã tải");
    task.join().unwrap();
}

#[test]
#[ignore = "requires an isolated broker session"]
fn filter_reload() {
    assert!(otherwise::renderer::install_broker(
        otherwise_net::Broker::new().with_filters(otherwise_net::filters::Filters::parse(
            "127.0.0.1##.ADFooter"
        ))
    ));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/article", listener.local_addr().unwrap());
    let server = thread::spawn(move || {
        for _ in 0..3 {
            let (mut stream, _) = listener.accept().unwrap();
            for line in BufReader::new(&stream).lines() {
                if line.unwrap().is_empty() {
                    break;
                }
            }
            let body = "<p>news</p><div class='ADFooter'>sponsor</div>";
            write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
        }
    });
    let mut tab = Tab::default();
    tab.navigate(&url);
    for i in 0..3 {
        if i > 0 {
            otherwise::renderer::toggle_exception(tab.page.address());
            tab.reload();
        }
        load(&mut tab);
        assert_eq!(otherwise::renderer::exception(&url), Some(i == 1));
        let start = Instant::now();
        while !tab.update_layout(400.) {
            assert!(
                start.elapsed() < Duration::from_secs(6),
                "{:?}",
                tab.article
            );
            thread::sleep(Duration::from_millis(10));
        }
        let commands = &tab.frame.as_ref().unwrap().commands;
        assert!(commands.iter().any(|c| c.text == "news"));
        assert_eq!(commands.iter().any(|c| c.text == "sponsor"), i == 1);
    }
    server.join().unwrap();
}

#[test]
fn storage_tabs_and_reload() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/storage", listener.local_addr().unwrap());
    let server = thread::spawn(move || {
        for script in [
            "localStorage.setItem('k','shared');sessionStorage.setItem('k','tab');",
            "document.querySelector('p').textContent=localStorage.getItem('k')+'/'+sessionStorage.getItem('k');",
            "document.querySelector('p').textContent=localStorage.getItem('k')+'/'+sessionStorage.getItem('k');localStorage.clear();",
            "document.querySelector('p').textContent=String(localStorage.length);",
        ] {
            let (mut stream, _) = listener.accept().unwrap();
            for line in BufReader::new(&stream).lines() {
                if line.unwrap().is_empty() {
                    break;
                }
            }
            let body = format!("<p>start</p><script>{script}</script>");
            write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
        }
    });
    let mut a = Tab::default();
    a.navigate(&url);
    load(&mut a);
    assert_eq!(otherwise::content(&a).1, "start");
    let mut b = Tab::default();
    b.navigate(&url);
    load(&mut b);
    assert_eq!(otherwise::content(&b).1, "shared/null");
    a.reload();
    load(&mut a);
    assert_eq!(otherwise::content(&a).1, "shared/tab");
    b.reload();
    load(&mut b);
    assert_eq!(otherwise::content(&b).1, "0");
    server.join().unwrap();
}
#[test]
fn async_fetch() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/page", listener.local_addr().unwrap());
    let server = thread::spawn(move || {
        for (path, body) in [
            (
                "/page",
                r#"<p>pending</p><script>
    const ctrl=new AbortController();
    let aborted=false;
    fetch('/never',{signal:ctrl.signal}).catch(e=>aborted=e.name==='AbortError');
    ctrl.abort();
    fetch(new Request('/data')).then(r=>r.json()).then(obj=>{
        document.querySelector('p').textContent=aborted?obj.value:'failed';
    });
    </script>"#,
            ),
            ("/data", r#"{"value":"done"}"#),
        ] {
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
            write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
        }
    });
    let mut tab = Tab::default();
    tab.navigate(&url);
    load(&mut tab);
    assert_eq!(otherwise::content(&tab).1, "pending");
    let start = Instant::now();
    loop {
        tab.update_layout(410.);
        if tab
            .frame
            .as_ref()
            .is_some_and(|f| f.commands.iter().any(|c| c.text == "done"))
        {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(6));
        thread::sleep(Duration::from_millis(20));
    }
    server.join().unwrap();
}

#[test]
fn script_cookie_boundaries() {
    let tab = scripted(
        "Set-Cookie: private=mock; HttpOnly; Path=/\r\nSet-Cookie: readable=mock; Path=/\r\n",
        r#"
    const before=document.cookie;
    document.cookie='private=other; Path=/';
    document.cookie='blocked=value; Secure';
    document.cookie='added=ok; Path=/';
    document.cookie='readable=x; Max-Age=0; Path=/';
    document.querySelector('p').textContent=before==='readable=mock' && document.cookie==='added=ok'?'ok':'failed';
 "#,
    );
    assert_eq!(otherwise::content(&tab).1, "ok");
}

#[test]
fn connect_policy_rejects_before_transport() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", server.local_addr().unwrap());
    let send = server.try_clone().unwrap();
    let service = thread::spawn(move || {
        let (mut stream, _) = send.accept().unwrap();
        for line in BufReader::new(&stream).lines() {
            if line.unwrap().is_empty() {
                break;
            }
        }
        let body = "<p>start</p><script>fetch('/denied').catch(()=>document.querySelector('p').textContent='blocked')</script>";
        write!(stream,"HTTP/1.1 200 OK\r\nContent-Security-Policy: connect-src 'none'\r\nContent-Type: text/html\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
    });
    let mut tab = Tab::default();
    tab.navigate(&url);
    load(&mut tab);
    service.join().unwrap();
    let start = Instant::now();
    loop {
        tab.update_layout(410.);
        if tab
            .frame
            .as_ref()
            .is_some_and(|f| f.commands.iter().any(|c| c.text == "blocked"))
        {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(3));
        thread::sleep(Duration::from_millis(25));
    }
    server.set_nonblocking(true).unwrap();
    assert_eq!(
        server.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}
