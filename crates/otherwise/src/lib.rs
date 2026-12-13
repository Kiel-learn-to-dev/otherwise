mod authority;
pub mod policy;
pub mod profile;
pub mod storage;
pub mod tabs;

#[cfg(test)]
mod tests {
    use super::tabs::*;
    #[test]
    fn back_tracks_navigation() {
        let mut tab = Tab::default();
        assert!(!tab.back_enabled());
        tab.navigate(SAMPLE);
        assert!(tab.back_enabled());
    }
    #[test]
    fn back_disables_at_start() {
        let mut tab = Tab::default();
        tab.navigate(SAMPLE);
        tab.step(false);
        assert!(!tab.back_enabled());
        assert!(tab.forward_enabled());
    }
}

#[cfg(test)]
mod reading {
    use super::*;
    #[test]
    fn fixture_and_errors() {
        assert!(article(RIVER).0.contains("Bến đò"));
        for source in ["<p>Thiếu tiêu đề", "<h1>Thiếu đoạn", &"x".repeat(65537)] {
            assert_eq!(article(source).0, "Không đọc được bài");
        }
    }
    #[test]
    fn bounded_scroll_survives_switch() {
        let mut tabs = tabs::Tabs::new();
        tabs.current().save_scroll(500., 120.);
        tabs.add();
        assert_eq!(tabs.current().scroll, 0.);
        tabs.select(0);
        assert_eq!(tabs.current().scroll, 120.);
    }
}

const RIVER: &str = include_str!("../../../tests/fixtures/river.html");
fn article(source: &str) -> (String, String) {
    match engine::read_fixture(source) {
        Some(a) => (a.heading, a.paragraphs.join("\n\n")),
        None => (
            "Không đọc được bài".into(),
            "Tài liệu thiếu nội dung hoặc vượt quá 64 KiB.".into(),
        ),
    }
}
pub fn content(tab: &tabs::Tab) -> (&str, &str) {
    use renderer::State;
    match tab.page {
        tabs::Page::River | tabs::Page::Local(_) => match &tab.article {
            Some(State::Ready(title, body, _) | State::LocalOnly(title, body)) => (title, body),
            Some(State::Network(otherwise_net::Error::Tls)) => {
                ("Không xác minh được TLS", "Kiểm tra chứng chỉ của máy chủ.")
            }
            Some(State::Network(otherwise_net::Error::Blocked)) => (
                "Trang bị bộ lọc chặn",
                "Dùng Menu để tắt lọc cho trang này nếu cần.",
            ),
            Some(State::Network(otherwise_net::Error::Body)) => (
                "Không đọc được nội dung trang",
                "Dữ liệu tải về bị lỗi hoặc tài liệu vượt quá giới hạn 4 MiB.",
            ),
            Some(State::Network(_)) => (
                "Không tải được trang",
                "Kiểm tra kết nối mạng rồi nhấn Thử lại. Địa chỉ vẫn được giữ nguyên.",
            ),
            Some(State::Failed) => ("Không thể hiển thị trang", "Tiến trình hiển thị đã dừng."),
            _ => ("Đang tải trang…", ""),
        },
        tabs::Page::Blank => ("", ""),
        tabs::Page::Blocked => (
            "Không mở được địa chỉ này",
            "Nhập địa chỉ https://, tên miền hoặc từ khóa tìm kiếm rồi nhấn Enter.",
        ),
    }
}

#[test]
fn only_submit_navigates() {
    let mut tab = tabs::Tab::default();
    for ch in tabs::SAMPLE.chars() {
        tab.draft.push(ch);
        assert_eq!(tab.page, tabs::Page::Blank);
    }
    tab.submit();
    assert_eq!(tab.page, tabs::Page::River);
}

#[test]
fn tab_strip_and_drafts() {
    let mut tabs = tabs::Tabs::new();
    tabs.current().draft = "bản nháp".into();
    assert!(!tabs.show_strip());
    tabs.add();
    assert!(tabs.show_strip());
    tabs.cycle();
    assert_eq!(tabs.current().draft, "bản nháp");
    tabs.close(1);
    assert!(!tabs.show_strip());
}
pub mod renderer;
pub mod webauthn;

#[test]
fn identity_survives_index_change_and_reload_invalidates_reply() {
    let mut tabs = tabs::Tabs::new();
    tabs.add();
    tabs.current().navigate(tabs::SAMPLE);
    let first = tabs.current().document();
    tabs.close(0);
    assert_eq!(tabs.current().document(), first);
    tabs.current().navigate(tabs::SAMPLE);
    let next = tabs.current().document();
    assert_eq!(first.tab, next.tab);
    assert_ne!(first.id, next.id);
    assert!(next.generation > first.generation);
    tabs.add();
    assert_ne!(tabs.current().document().tab, first.tab);
}
mod frame;
mod runtime;
