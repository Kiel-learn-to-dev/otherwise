use otherwise::{
    policy::{MemoryPressure, ProtectionReason, TabSafety},
    tabs::Tabs,
};
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    thread,
    time::{Duration, Instant},
};

fn load(tab: &mut otherwise::tabs::Tab) {
    tab.ensure_renderer(env!("CARGO_BIN_EXE_otherwise").as_ref());
    let start = Instant::now();
    while !tab.poll() {
        assert!(start.elapsed() < Duration::from_secs(8));
        thread::sleep(Duration::from_millis(10));
    }
}

fn serve_pages(bodies: Vec<&'static str>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    thread::spawn(move || {
        for body in bodies {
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
        }
    });
    format!("http://{addr}/")
}

#[test]
fn resource_policy_protects_media_forms_io_unknown_and_active_tabs() {
    let media_body = concat!(
        "<h1>Nhạc</h1><p>playing</p><video id='v'></video><script>",
        "const v=document.getElementById('v');const ms=new MediaSource();",
        "v.src=URL.createObjectURL(ms);ms.addSourceBuffer('audio/mp4').appendBuffer(new Uint8Array(64),0,10);",
        "v.play();",
        "</script>"
    );
    let static_body = "<h1>Bài báo</h1><p>Nội dung đọc tĩnh.</p>";
    let base = serve_pages(vec![
        media_body,
        static_body,
        static_body,
        static_body,
        static_body,
        static_body,
    ]);

    let mut tabs = Tabs::new();
    // Tab 0: playing media (background later)
    tabs.current().navigate(&format!("{base}media"));
    load(tabs.current());
    let start = Instant::now();
    while !tabs.current().media_active() {
        tabs.current().update_layout(420.);
        assert!(start.elapsed() < Duration::from_secs(5));
        thread::sleep(Duration::from_millis(20));
    }

    // Tab 1: safe idle background tab (with saved scroll and draft)
    tabs.add();
    tabs.current().navigate(&format!("{base}idle"));
    load(tabs.current());
    tabs.current().save_scroll(200., 80.);
    tabs.current().draft = "ghi chú".into();

    // Tab 2: background tab with dirty form
    tabs.add();
    tabs.current().navigate(&format!("{base}form"));
    load(tabs.current());
    tabs.current().dirty_form = true;

    // Tab 3: background tab with active I/O
    tabs.add();
    tabs.current().navigate(&format!("{base}io"));
    load(tabs.current());
    tabs.current().active_io = true;

    // Tab 4: background tab with unknown state (not yet polled -> Loading)
    tabs.add();
    tabs.current().navigate(&format!("{base}unknown"));
    tabs.current()
        .ensure_renderer(env!("CARGO_BIN_EXE_otherwise").as_ref());

    // Tab 5: active blank tab
    tabs.add();
    assert_eq!(tabs.active, 5);

    assert_eq!(
        tabs.items[0].safety(false),
        TabSafety::Protected(ProtectionReason::PlayingMedia)
    );
    assert_eq!(tabs.items[1].safety(false), TabSafety::SafeToDiscard);
    assert_eq!(
        tabs.items[2].safety(false),
        TabSafety::Protected(ProtectionReason::DirtyForm)
    );
    assert_eq!(
        tabs.items[3].safety(false),
        TabSafety::Protected(ProtectionReason::ActiveIo)
    );
    assert_eq!(
        tabs.items[4].safety(false),
        TabSafety::Protected(ProtectionReason::UnknownState)
    );
    assert_eq!(
        tabs.items[5].safety(true),
        TabSafety::Protected(ProtectionReason::ActiveTab)
    );

    // No pressure -> no discards (no time-based eviction)
    let calm = tabs.apply_memory_pressure(MemoryPressure {
        used_bytes: 50 * 1024 * 1024,
        budget_bytes: 100 * 1024 * 1024,
        per_tab_estimate_bytes: 30 * 1024 * 1024,
    });
    assert_eq!(calm.tabs_discarded, 0);
    assert_eq!(calm.frames_cleared, 0);

    // High pressure -> only safe idle background tab (Tab 1) is discarded
    let stressed = tabs.apply_memory_pressure(MemoryPressure {
        used_bytes: 200 * 1024 * 1024,
        budget_bytes: 100 * 1024 * 1024,
        per_tab_estimate_bytes: 40 * 1024 * 1024,
    });
    assert_eq!(stressed.tabs_discarded, 1);
    assert_eq!(stressed.protected_tabs, 5);
    assert!(tabs.items[0].media_active());
    assert_eq!(tabs.items[0].discard_count, 0);
    assert_eq!(tabs.items[1].discard_count, 1);
    assert!(tabs.items[1].discarded);
    assert_eq!(tabs.items[1].scroll, 80.);
    assert_eq!(tabs.items[1].draft, "ghi chú");
    assert_eq!(tabs.items[2].discard_count, 0);
    assert_eq!(tabs.items[3].discard_count, 0);
    assert_eq!(tabs.items[4].discard_count, 0);

    // Revisiting Tab 1 reloads it while preserving scroll
    tabs.select(1);
    load(tabs.current());
    assert!(!tabs.current().discarded);
    assert_eq!(tabs.current().scroll, 80.);
}
