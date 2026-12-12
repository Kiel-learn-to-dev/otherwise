use otherwise_net::filters::Filters;
#[test]
fn context_and_exceptions() {
    let filters =
        Filters::parse("||ads.example.org^$script,third-party\n@@||ads.example.org/keep.js$script");
    let blocked = |path: &str, source: &str, kind: &str| {
        filters.blocks(&format!("https://ads.example.org/{path}"), source, kind)
    };
    assert!(blocked("ad.js", "https://example.com", "script"));
    assert!(!blocked("ad.js", "https://example.org", "script"));
    assert!(!blocked("ad.js", "https://example.com", "image"));
    assert!(!blocked("keep.js", "https://example.com", "script"));
}

#[test]
fn cosmetics_respect_site_and_exceptions() {
    let f = Filters::parse(
        "##.banner\nnews.example.org#@#.banner\nnews.example.org###promo\nnews.example.org##.complex:hover",
    );
    assert_eq!(f.cosmetics("https://news.example.org/"), "#promo");
    assert_eq!(f.cosmetics("https://example.com/"), ".banner");
}

#[test]
#[ignore = "requires pinned local snapshots"]
fn snapshot() {
    let f = Filters::load(std::path::Path::new("../../filters-local")).unwrap();
    assert!(f.cosmetics("http://127.0.0.1:1234/article").is_empty());
    let rules = f.cosmetics("https://example.com/article");
    assert!(
        rules.lines().any(|s| s == ".ADFooter"),
        "{} {:?}",
        rules.len(),
        rules
            .lines()
            .filter(|s| s.starts_with(".AD"))
            .take(6)
            .collect::<Vec<_>>()
    );
}

#[test]
fn failed_refresh_preserves_rules() {
    let broker = otherwise_net::Broker::new().with_filters(Filters::parse("/start$document"));
    broker.toggle_exception("https://example.com");
    let dir = std::env::temp_dir().join(format!("otherwise-list-test-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(self.0.join("easylist.txt"));
            let _ = std::fs::remove_dir(&self.0);
        }
    }
    let _cleanup = Cleanup(dir.clone());
    for data in [vec![], b"[Adblock Plus 2.0]".to_vec(), vec![b'x'; 4194305]] {
        std::fs::write(dir.join("easylist.txt"), data).unwrap();
        assert!(broker.refresh(&dir).is_err());
        assert!(broker.exempt("https://example.com"));
        assert_eq!(
            broker.get("http://127.0.0.1:0/start").unwrap_err(),
            otherwise_net::Error::Denied
        );
        assert_eq!(
            broker.get("http://127.0.0.1:31777/start").unwrap_err(),
            otherwise_net::Error::Blocked
        );
    }
}
