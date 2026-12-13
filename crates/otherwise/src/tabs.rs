use crate::renderer::{Renderer, State};
use std::sync::atomic::{AtomicU64, Ordering};

fn next_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}
struct Identity(ipc::Document);
impl Drop for Identity {
    fn drop(&mut self) {
        if let Ok(mut store) = crate::storage::STORE.lock() {
            store.close(self.0.tab);
        }
    }
}
impl Default for Identity {
    fn default() -> Self {
        Self(ipc::Document {
            tab: next_id(),
            id: next_id(),
            generation: 0,
        })
    }
}
pub const SAMPLE: &str = "otherwise:river";
#[derive(Clone, Debug, Eq, PartialEq, Default)]
pub enum Page {
    #[default]
    Blank,
    River,
    Blocked,
    Local(String),
}
impl Page {
    pub fn address(&self) -> &str {
        match self {
            Self::Local(url) => url,
            Self::Blank => "",
            Self::River => SAMPLE,
            Self::Blocked => "",
        }
    }
    /// Short name for a tab: the site for web pages, never the full address.
    pub fn label(&self) -> String {
        match self {
            Self::Local(url) => {
                let rest = url.split_once("://").map_or(url.as_str(), |(_, r)| r);
                let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
                host.strip_prefix("www.").unwrap_or(host).to_owned()
            }
            other => other.title().to_owned(),
        }
    }
    pub fn title(&self) -> &'static str {
        match self {
            Self::Local(_) => "Trang web",
            Self::Blank => "Tab mới",
            Self::River => "Bến đò buổi sớm",
            Self::Blocked => "Không mở được",
        }
    }
    fn resolve(input: &str) -> Self {
        match input.trim() {
            "" | "about:blank" => Self::Blank,
            SAMPLE => Self::River,
            text => otherwise_net::resolve_address_bar(text, true)
                .map(Self::Local)
                .unwrap_or(Self::Blocked),
        }
    }
}

#[derive(Default)]
pub struct Tab {
    pub page: Page,
    renderer: Option<Renderer>,
    launch: Option<crate::renderer::Launch>,
    identity: Identity,
    pub article: Option<State>,
    pub frame: Option<engine::paint::List>,
    past: Vec<(Page, f32)>,
    future: Vec<(Page, f32)>,
    pub draft: String,
    pub scroll: f32,
    pub dirty_form: bool,
    pub active_io: bool,
    pub discarded: bool,
    pub discard_count: u32,
    authenticator: Option<std::sync::Arc<dyn crate::webauthn::Authenticator>>,
}
impl Tab {
    pub fn document(&self) -> ipc::Document {
        self.identity.0
    }
    pub fn media_active(&self) -> bool {
        self.renderer.as_ref().is_some_and(|r| r.media_active)
    }
    pub fn loading(&self) -> bool {
        matches!(self.article, Some(State::Loading))
    }
    pub fn stop_loading(&mut self) {
        if self.loading() {
            self.launch = None;
        self.renderer = None;
            self.identity.0.generation += 1;
            self.article = Some(State::Failed);
        }
    }
    pub fn safety(&self, is_active: bool) -> crate::policy::TabSafety {
        let safety_known = matches!(self.page, Page::Blank | Page::Blocked)
            || matches!(self.article, Some(State::Ready(..) | State::LocalOnly(..)));
        crate::policy::classify_tab(crate::policy::TabSignals {
            is_active,
            media_active: self.media_active(),
            dirty_form: self.dirty_form,
            active_io: self.active_io,
            safety_known,
        })
    }
    pub fn discard(&mut self) {
        self.launch = None;
        self.renderer = None;
        self.frame = None;
        self.article = None;
        self.identity.0.generation += 1;
        self.discarded = true;
        self.discard_count += 1;
    }
    pub fn set_authenticator(&mut self, auth: std::sync::Arc<dyn crate::webauthn::Authenticator>) {
        self.authenticator = Some(auth);
    }
    pub fn start_navigation(&mut self, exe:&std::path::Path) {
        if self.article.is_some(){return;}
        let address=match &self.page {
            Page::River=>None,
            Page::Local(url)=>Some(url.clone()),
            _=>return,
        };
        self.launch=Some(crate::renderer::Launch::start(exe,self.document(),address,self.authenticator.clone()));
        self.article=Some(State::Loading);
    }
    pub fn ensure_renderer(&mut self, exe: &std::path::Path) {
        if !matches!(self.page, Page::River | Page::Local(_)) || self.article.is_some() {
            return;
        }
        let address = match &self.page {
            Page::Local(url) => Some(url.clone()),
            _ => None,
        };
        self.accept_renderer(Renderer::open_with_authenticator(exe,self.document(),address,self.authenticator.clone()));
    }
    fn accept_renderer(&mut self,result:std::io::Result<Renderer>) {
        match result {
            Ok(worker) => {
                self.renderer = Some(worker);
                self.article = Some(State::Loading);
            }
            Err(_) if self.page != Page::River => self.article = Some(State::Failed),
            Err(error) => {
                // Only this embedded fixture may be parsed in the coordinator.
                let (title, body) = crate::article(crate::RIVER);
                self.article = Some(State::LocalOnly(
                    title,
                    format!(
                        "Chỉ đọc bài cục bộ. Không tạo được AppContainer ({:?}).\n\n{body}",
                        error.kind()
                    ),
                ));
            }
        }
    }
    pub fn activate(&mut self,id:u32) {
        if id!=0 && self.frame.as_ref().is_some_and(|f|f.commands.iter().any(|c|c.action==id))
            && let Some(r)=self.renderer.as_mut() {
            r.click=Some(id);
        }
    }
    pub fn update_layout(&mut self, width: f32) -> bool {
        if !matches!(self.page, Page::Local(_))
            || !matches!(self.article, Some(State::Ready(..)))
            || (self.frame.as_ref().is_some_and(|f| f.width == width)
                && !self.renderer.as_ref().is_some_and(|r| r.needs_frame()))
            || !(1. ..=16384.).contains(&width)
        {
            return false;
        }
        let Some(r) = self.renderer.as_mut() else {
            return false;
        };
        match r.layout(width) {
            Ok(None) => return false,
            Ok(Some(frame)) => {
                if let Some(href)=r.href.take() && let Some(target)=otherwise_net::navigation_target(self.page.address(),&href) {
                    self.navigate(&target);
                    return true;
                }
                if let Some(previous) = self.frame.as_mut() {
                    return !previous.update(frame).regions.is_empty();
                }
                self.frame = Some(frame);
            }
            Err(_) => {
                self.launch = None;
        self.renderer = None;
                self.frame = None;
                self.article = Some(State::Failed);
            }
        }
        true
    }
    pub fn poll(&mut self) -> bool {
        if let Some(launch)=self.launch.as_mut(){
            let Some(result)=launch.poll() else {return false;};
            self.launch=None;
            self.accept_renderer(result);
            if !self.loading(){return true;}
        }
        let current = self.document();
        let Some(worker) = self.renderer.as_mut() else {
            return false;
        };
        match worker.poll(current) {
            State::Loading | State::Unchanged => return false,
            State::Discarded => {
                self.launch = None;
        self.renderer = None;
                return false;
            }
            State::Failed => {
                self.launch = None;
        self.renderer = None;
                self.frame = None;
                self.article = Some(State::Failed);
            }
            State::Network(err) => {
                self.launch = None;
        self.renderer = None;
                self.article = Some(State::Network(err));
            }
            state => {
                if let Some(url) = worker.address.take() {
                    if self.draft == self.page.address() {
                        self.draft = url.clone();
                    }
                    self.page = Page::Local(url);
                }
                self.discarded = false;
                self.article = Some(state);
            }
        }
        true
    }
    pub fn reload(&mut self) {
        self.load(self.page.clone());
    }
    pub fn links(&self) -> Vec<String> {
        match (&self.page, &self.article) {
            (Page::Local(base), Some(State::Ready(_, _, links))) => links
                .iter()
                .filter_map(|href| otherwise_net::navigation_target(base, href))
                .collect(),
            _ => vec![],
        }
    }
    pub fn follow(&mut self, index: usize) {
        if let Some(url) = self.links().get(index) {
            self.navigate(url);
        }
    }
    pub fn submit(&mut self) {
        let draft = std::mem::take(&mut self.draft);
        self.navigate(&draft);
    }
    pub fn save_scroll(&mut self, position: f32, limit: f32) {
        self.scroll = position.clamp(0., limit.max(0.));
    }
    pub fn forward_enabled(&self) -> bool {
        !self.future.is_empty()
    }
    pub fn back_enabled(&self) -> bool {
        !self.past.is_empty()
    }
    pub fn navigate(&mut self, input: &str) {
        let next = Page::resolve(input);
        let typed = input.trim().to_owned();
        if next != self.page {
            self.past.push((self.page.clone(), self.scroll));
            if self.past.len() > 128 {
                self.past.remove(0);
            }
            self.future.clear();
        }
        let invalid = next == Page::Blocked;
        self.load(next);
        if invalid {
            // Keep what the user typed so they can fix it. Never show a made-up address.
            self.draft = typed;
        }
    }
    fn load(&mut self, page: Page) {
        self.launch = None;
        self.renderer = None;
        self.frame = None;
        self.article = None;
        self.identity.0.id = next_id();
        self.identity.0.generation += 1;
        self.page = page.clone();
        self.draft = page.address().into();
        self.scroll = 0.;
        self.dirty_form = false;
        self.active_io = false;
        self.discarded = false;
    }
    pub fn step(&mut self, forward: bool) {
        let (src, dest) = if forward {
            (&mut self.future, &mut self.past)
        } else {
            (&mut self.past, &mut self.future)
        };
        if let Some((page, scroll)) = src.pop() {
            dest.push((self.page.clone(), self.scroll));
            self.load(page);
            self.scroll = scroll;
        }
    }
}
pub struct Tabs {
    pub items: Vec<Tab>,
    pub active: usize,
    closed: Vec<Page>,
}
impl Default for Tabs {
    fn default() -> Self {
        Self::new()
    }
}
impl Tabs {
    pub fn show_strip(&self) -> bool {
        self.items.len() > 1
    }
    pub fn cycle(&mut self) {
        self.active = (self.active + 1) % self.items.len();
    }
    pub fn new() -> Self {
        Self {
            items: vec![Tab::default()],
            active: 0,
            closed: Vec::new(),
        }
    }
    pub fn can_reopen(&self) -> bool {
        !self.closed.is_empty()
    }
    /// Opens the most recently closed tab again at its address.
    pub fn reopen(&mut self) -> bool {
        let Some(page) = self.closed.pop() else {
            return false;
        };
        self.add();
        self.current().navigate(page.address());
        true
    }
    pub fn apply_memory_pressure(
        &mut self,
        pressure: crate::policy::MemoryPressure,
    ) -> crate::policy::ReclaimReport {
        use crate::policy::{ReclaimReport, TabSafety};
        let mut report = ReclaimReport::default();
        for (i, tab) in self.items.iter().enumerate() {
            if matches!(tab.safety(i == self.active), TabSafety::Protected(_)) {
                report.protected_tabs += 1;
            }
        }
        if pressure.used_bytes <= pressure.budget_bytes {
            return report;
        }
        let mut projected = pressure.used_bytes;
        // Pass 1: evict off-screen paint caches on background tabs without stopping renderers.
        for (i, tab) in self.items.iter_mut().enumerate() {
            if i != self.active && tab.frame.take().is_some() {
                report.frames_cleared += 1;
            }
        }
        // Pass 2: discard only SafeToDiscard background tabs that hold a live renderer.
        let est = pressure.per_tab_estimate_bytes.max(1);
        for (i, tab) in self.items.iter_mut().enumerate() {
            if projected <= pressure.budget_bytes {
                break;
            }
            if tab.discarded || tab.renderer.is_none() {
                continue;
            }
            if tab.safety(i == self.active) == TabSafety::SafeToDiscard {
                tab.discard();
                report.tabs_discarded += 1;
                projected = projected.saturating_sub(est);
            }
        }
        report
    }
    pub fn current(&mut self) -> &mut Tab {
        &mut self.items[self.active]
    }
    pub fn add(&mut self) {
        self.active = self.items.len();
        self.items.push(Tab::default());
    }
    pub fn select(&mut self, i: usize) {
        if i < self.items.len() {
            self.active = i;
        }
    }
    pub fn close(&mut self, i: usize) -> bool {
        if i >= self.items.len() {
            return false;
        }
        if self.items.len() == 1 {
            return true;
        }
        let gone = self.items.remove(i);
        if gone.page != Page::Blank {
            self.closed.push(gone.page.clone());
            if self.closed.len() > 16 {
                self.closed.remove(0);
            }
        }
        if i < self.active || self.active == self.items.len() {
            self.active -= 1;
        }
        false
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn navigation() {
        let mut t = Tab::default();
        t.step(false);
        t.navigate(SAMPLE);
        t.navigate("javascript:alert(1)");
        assert_eq!(t.page, Page::Blocked);
        assert_eq!(t.draft, "javascript:alert(1)");
        t.step(false);
        assert_eq!(t.page, Page::River);
        t.step(true);
        assert_eq!(t.page, Page::Blocked);
        t.step(false);
        t.navigate("about:blank");
        t.step(true);
        assert_eq!(t.page, Page::Blank);
    }
    #[test]
    fn only_safe_routes() {
        for u in [
            "otherwise:river/../",
            "file:///C:/",
            "javascript:alert(1)",
            "http://music.youtube.com",
            "https://192.168.0.1/",
            "otherwise:river?x",
        ] {
            assert_eq!(Page::resolve(u), Page::Blocked, "{u}");
        }
        assert_eq!(
            Page::resolve("https://music.youtube.com"),
            Page::Local("https://music.youtube.com/".into())
        );
        assert!(
            matches!(Page::resolve("tìm kiếm"), Page::Local(u) if u.contains("google.com/search"))
        );
        assert_eq!(
            Page::resolve("vnexpress.net"),
            Page::Local("https://vnexpress.net/".into())
        );
    }
    #[test]
    fn labels_show_site_only_and_closed_tabs_reopen() {
        assert_eq!(
            Page::Local("https://www.vnexpress.net/bai?token=secret".into()).label(),
            "vnexpress.net"
        );
        assert_eq!(Page::Blank.label(), "Tab mới");
        let mut t = Tabs::new();
        t.current().navigate(SAMPLE);
        t.add();
        assert!(!t.can_reopen());
        t.close(0);
        assert!(t.can_reopen());
        assert!(t.reopen());
        assert_eq!(t.current().page, Page::River);
        assert!(!t.can_reopen());
        assert!(!t.reopen());
    }
    #[test]
    fn tab_identity() {
        let mut t = Tabs::new();
        t.add();
        t.current().navigate(SAMPLE);
        t.current().scroll = -70.;
        t.add();
        t.select(1);
        assert!(!t.close(0));
        assert_eq!(t.active, 0);
        assert_eq!(t.current().scroll, -70.);
        assert_eq!(t.current().page, Page::River);
        t.select(99);
        assert!(!t.close(99));
        assert_eq!(t.active, 0);
        t.select(1);
        assert!(!t.close(1));
        assert_eq!(t.active, 0);
        assert!(t.close(0));
    }
    #[test]
    fn stop_loading_preserves_url_and_invalidates_generation() {
        let mut t = Tab::default();
        t.navigate("http://127.0.0.1:8080/news");
        t.article = Some(State::Loading);
        let gen_before = t.document().generation;
        assert!(t.loading());
        t.stop_loading();
        assert!(!t.loading());
        assert_eq!(t.draft, "http://127.0.0.1:8080/news");
        assert!(t.document().generation > gen_before);
        assert!(matches!(t.article, Some(State::Failed)));
    }
}
