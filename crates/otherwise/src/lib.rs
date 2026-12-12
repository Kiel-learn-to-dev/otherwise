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
pub fn content(page: tabs::Page) -> (String, String) {
    match page {
        tabs::Page::River => article(RIVER),
        tabs::Page::Blank => Default::default(),
        tabs::Page::Blocked => (
            "Ngoại tuyến".into(),
            "Mở Menu để đọc bài mẫu trên máy.".into(),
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
