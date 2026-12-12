#![windows_subsystem = "windows"]
use otherwise::tabs::Tabs;

slint::slint! {
 #[edition = "1.19"]
 import { Palette, Button, LineEdit, ScrollView } from "std-widgets.slint";
 component Tool inherits Button {
    min-width: 38px;
    max-width: 44px;
 }
 export component Browser inherits Window {
    title: "Otherwise";
    preferred-width: 820px;
    preferred-height: 540px;
    background: Palette.background;
    in property <bool> can-back;
    in property <bool> can-forward;
    in-out property <string> address;

    in property <[string]> links;
    in property <bool> failed;
    in property <string> heading;
    in property <string> body;
    out property <float> offset: -reader.content-y / 1px;
    out property <float> limit: max(0px,reader.content-height - reader.visible-height) / 1px;
    public function restore(pos:float) { reader.content-y = -min(pos, root.limit)*1px; }
    in property <[string]> titles;
    in property <int> active;
    callback action(string);
    public function focus-address(){field.focus(); field.select-all();}
    forward-focus: field;
    FocusScope {
        capture-key-pressed(e) => {
            if e.modifiers.control && e.text == "l" { field.focus(); field.select-all(); return accept; }
            if e.modifiers.alt && e.text == Key.LeftArrow { root.action("back"); return accept; }
            if e.modifiers.alt && e.text == Key.RightArrow { root.action("forward"); return accept; }
            if e.modifiers.control && e.text == "t" { root.action("new"); return accept; }
            if e.modifiers.control && e.text == "w" { root.action("close"); return accept; }
            if e.modifiers.control && e.text == Key.Tab { root.action("cycle"); return accept; }
            if e.text == Key.F5 { root.action("reload"); return accept; }
            return reject;
        }
    VerticalLayout {
        Rectangle {
            background: Palette.background;
            height: 54px;
            HorizontalLayout {
                padding: 9px;
                spacing: 6px;
                Tool { text: "←"; accessible-label: "Quay lại"; enabled: root.can-back; clicked => {root.action("back");} }
                Tool { text: "→"; accessible-label: "Tiến"; enabled: root.can-forward; clicked => {root.action("forward");} }
                Button { text: "Tải lại"; accessible-label: "Tải lại"; clicked => {root.action("reload");} }
                Rectangle {
                    horizontal-stretch: 1;
                    background: Palette.background;
                    border-color: field.has-focus ? #468bd6 : #858585;
                    border-width: 1px;
                    border-radius: 8px;
                    field := TextInput {
                    x: 10px;
                    width: parent.width - 20px;
                    height: parent.height;
                    vertical-alignment: center;
                    single-line: true;
                    horizontal-stretch: 1;
                    accessible-label: "Địa chỉ";
                    accessible-role: text-input;
                    text <=> root.address;
                    accepted => { root.action("go"); }
                    }
                }
                Button { text: "Menu"; accessible-label: "Menu"; clicked => { menu.show(); } }
            }
        }
        if root.titles.length > 1 : HorizontalLayout {
            height: 36px;
            spacing: 3px;
            for title[i] in root.titles: Button {
                text: title;
                checked: root.active == i;
                clicked => {root.action(i + "");}
            }
        }
        if root.failed : Button { text: "Thử lại"; accessible-label: "Thử lại"; clicked => { root.action("reload"); } }
        reader := ScrollView {
            content-width: self.visible-width;
            content-height: paper.preferred-height;
            paper := VerticalLayout {
                width: reader.visible-width;
                padding-left: max(24px,(self.width - 600px)/2);
                padding-right: self.padding-left;
                padding-top: 46px;
                padding-bottom: 60px;
                spacing: 22px;
                Text { text: root.heading; font-size: 32px; font-weight: 700; wrap: word-wrap; }
                Text { text: root.body; font-size: 19px; wrap: word-wrap; }
                for target[i] in root.links: Button {
                    text: target;
                    accessible-label: target;
                    clicked => { root.action("link-" + i); }
                }
            }
        }
    }
    }
    menu := PopupWindow {
        x: root.width - 215px; y: 50px;
        width: 205px; height: 128px;
        VerticalLayout {
            padding: 6px;
            Button { text: "Tab mới"; clicked => { menu.close(); root.action("new"); } }
            Button { text: "Đóng tab"; clicked => { menu.close(); root.action("close"); } }
            Button { text: "Bến đò buổi sớm"; clicked => { menu.close(); root.action("sample"); } }
        }
    }
 }
}
fn display(ui: &Browser, tab: &otherwise::tabs::Tab) {
    let (heading, body) = otherwise::content(tab);
    ui.set_failed(matches!(
        tab.article,
        Some(otherwise::renderer::State::Failed | otherwise::renderer::State::Network(_))
    ));
    let links: Vec<slint::SharedString> = tab.links().into_iter().map(Into::into).collect();
    ui.set_links(links.as_slice().into());
    ui.set_heading(heading.into());
    ui.set_body(body.into());
}
fn refresh(ui: &Browser, tabs: &mut Tabs) {
    let tab = tabs.current();
    display(ui, tab);
    ui.invoke_restore(tab.scroll);
    ui.set_can_back(tab.back_enabled());
    ui.set_can_forward(tab.forward_enabled());
    ui.set_address(tab.draft.as_str().into());
    let titles: Vec<slint::SharedString> = if tabs.show_strip() {
        tabs.items.iter().map(|t| t.page.title().into()).collect()
    } else {
        vec![]
    };
    ui.set_titles(titles.as_slice().into());
    ui.set_active(tabs.active as i32);
}
fn main() -> Result<(), slint::PlatformError> {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--renderer")) {
        if otherwise::renderer::worker().is_err() {
            std::process::exit(2);
        }
        return Ok(());
    }
    let ui = Browser::new()?;
    let mut tabs = Tabs::new();
    refresh(&ui, &mut tabs);
    let weak = ui.as_weak();
    let exe = std::env::current_exe().map_err(|e| slint::PlatformError::Other(e.to_string()))?;
    let tabs = std::rc::Rc::new(std::cell::RefCell::new(tabs));
    let monitor = slint::Timer::default();
    let observed = tabs.clone();
    let window = ui.as_weak();
    monitor.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(100),
        move || {
            let mut tabs = observed.borrow_mut();
            let active = tabs.active;
            for (i, tab) in tabs.items.iter_mut().enumerate() {
                if i == active
                    && matches!(tab.article, Some(otherwise::renderer::State::Loading))
                    && let Some(ui) = window.upgrade()
                {
                    tab.draft = ui.get_address().into();
                }
                if tab.poll()
                    && i == active
                    && let Some(ui) = window.upgrade()
                {
                    display(&ui, tab);
                    if matches!(tab.article, Some(otherwise::renderer::State::Ready(..))) {
                        ui.set_address(tab.draft.as_str().into());
                        ui.invoke_restore(tab.scroll);
                    }
                }
            }
        },
    );
    ui.on_action(move |cmd| {
        let mut tabs = tabs.borrow_mut();
        let Some(ui) = weak.upgrade() else { return };
        let tab = tabs.current();
        tab.draft = ui.get_address().to_string();
        if !matches!(tab.article, Some(otherwise::renderer::State::Loading)) {
            tab.save_scroll(ui.get_offset(), ui.get_limit());
        }
        match cmd.as_str() {
            s if s.starts_with("link-") => {
                if let Ok(i) = s[5..].parse() {
                    tab.follow(i);
                }
            }
            "go" => tab.submit(),
            "sample" => tab.navigate(otherwise::tabs::SAMPLE),
            "back" => tab.step(false),
            "forward" => tab.step(true),
            "reload" => tab.reload(),
            "new" => tabs.add(),
            "cycle" => tabs.cycle(),
            "close" => {
                let active = tabs.active;
                if tabs.close(active) {
                    let _ = ui.hide();
                    return;
                }
            }
            s => {
                if let Ok(i) = s.parse() {
                    tabs.select(i);
                }
            }
        }
        tabs.current().ensure_renderer(&exe);
        refresh(&ui, &mut tabs);
        if cmd == "new" {
            ui.invoke_focus_address();
        }
    });
    ui.run()
}
