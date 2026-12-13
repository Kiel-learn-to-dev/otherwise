#![windows_subsystem = "windows"]
use otherwise::tabs::Tabs;

slint::slint! {
 #[edition = "1.19"]
 import { Palette, Button, ScrollView } from "std-widgets.slint";
 global Theme {
    out property <bool> dark: Palette.color-scheme == ColorScheme.dark;
    out property <color> chrome: dark ? #19231f : #eaf0ed;
    out property <color> hover: dark ? #3d4a45 : #d8e2dd;
    out property <color> ink: dark ? #f6f9f7 : #1b3029;
    out property <color> muted: dark ? #c5d1cb : #394e46;
    out property <color> rule: dark ? #51635a : #bccbc4;
    out property <color> field: dark ? #34413c : #ffffff;
    out property <color> accent: dark ? #92e3bf : #00674b;
    out property <color> paper: #fffdf7;
    out property <color> paper-ink: #182d26;
    out property <string> icons: "Segoe Fluent Icons";
 }
 component IconButton inherits Rectangle {
    in property <string> glyph;
    in property <string> label;
    in property <bool> usable: true;
    in property <bool> danger: false;
    callback clicked();
    width: 36px;
    height: 30px;
    border-radius: 6px;
    background: area.has-hover && root.usable ? (root.danger ? #c42b1c : Theme.hover) : transparent;
    accessible-role: button;
    accessible-label: root.label;
    accessible-action-default => { if root.usable { root.clicked(); } }
    area := TouchArea { clicked => { if root.usable { root.clicked(); } } }
    Text {
        text: root.glyph;
        font-family: Theme.icons;
        font-size: 14px;
        horizontal-alignment: center;
        vertical-alignment: center;
        color: !root.usable ? Theme.muted.with-alpha(0.4) : (area.has-hover && root.danger ? #ffffff : Theme.ink);
    }
 }
 component MenuItem inherits Rectangle {
    in property <string> label;
    in property <bool> usable: true;
    in property <bool> ticked: false;
    callback clicked();
    height: 32px;
    border-radius: 5px;
    background: area.has-hover && root.usable ? Theme.hover : transparent;
    accessible-role: button;
    accessible-label: root.label;
    accessible-action-default => { if root.usable { root.clicked(); } }
    area := TouchArea { clicked => { if root.usable { root.clicked(); } } }
    HorizontalLayout {
        padding-left: 12px;
        padding-right: 12px;
        Text {
            text: root.label;
            font-size: 13px;
            vertical-alignment: center;
            overflow: elide;
            horizontal-stretch: 1;
            color: root.usable ? Theme.ink : Theme.muted.with-alpha(0.5);
        }
        if root.ticked : Text {
            text: "\u{E73E}";
            font-family: Theme.icons;
            font-size: 12px;
            vertical-alignment: center;
            color: Theme.accent;
        }
    }
 }
 component Grip inherits TouchArea {
    in property <int> code;
    callback grip(int);
    pointer-event(e) => {
        if e.kind == PointerEventKind.down && e.button == PointerEventButton.left {
            root.grip(root.code);
        }
    }
 }
 export struct DrawItem { left:float, top:float, w:float, h:float, ink:color, fill:color, stroke:float, size:float, label:string }
 export component Browser inherits Window {
    in property <[DrawItem]> commands;
    in property <float> canvas-height;
    in property <color> canvas-background;
    out property <float> viewport: reader.visible-width / 1px;
    private property <bool> painted: root.canvas-height > 0;
    title: "Otherwise";
    no-frame: true;
    preferred-width: 1100px;
    preferred-height: 700px;
    min-width: 520px;
    min-height: 320px;
    background: Theme.chrome;
    in property <bool> filter-available;
    in property <bool> exempt;
    in property <bool> can-back;
    in property <bool> can-forward;
    in property <bool> can-reopen;
    in property <bool> loading;
    in-out property <string> address;

    in property <[string]> links;
    in property <bool> failed;
    in property <string> heading;
    in property <string> body;
    out property <float> offset: -reader.content-y / 1px;
    out property <float> limit: max(0px,reader.content-height - reader.visible-height) / 1px;
    public function restore(pos:float) { reader.content-y = -clamp(pos, 0, root.limit)*1px; }
    in property <[string]> titles;
    in property <[bool]> playing;
    in property <int> active;
    callback action(string);
    callback drag();
    callback resize(int);
    public function focus-address(){field.focus(); field.select-all();}
    forward-focus: field;
    FocusScope {
        capture-key-pressed(e) => {
            if e.modifiers.control && e.text == "l" { field.focus(); field.select-all(); return accept; }
            if e.modifiers.alt && e.text == "l" { field.focus(); field.select-all(); return accept; }
            if e.modifiers.alt && e.text == Key.LeftArrow { root.action("back"); return accept; }
            if e.modifiers.alt && e.text == Key.RightArrow { root.action("forward"); return accept; }
            if e.modifiers.control && e.text == "t" { root.action("new"); return accept; }
            if e.modifiers.control && e.text == "w" { root.action("close"); return accept; }
            if e.modifiers.control && e.text == Key.Tab { root.action("cycle"); return accept; }
            if e.modifiers.alt && e.text >= "1" && e.text <= "9" { root.action(e.text == "1" ? "0" : e.text == "2" ? "1" : e.text == "3" ? "2" : e.text == "4" ? "3" : e.text == "5" ? "4" : e.text == "6" ? "5" : e.text == "7" ? "6" : e.text == "8" ? "7" : "8"); return accept; }
            if e.text == Key.F5 { root.action("reload"); return accept; }
            if e.text == Key.Escape && root.loading { root.action("stop"); return accept; }
            if e.text == Key.F11 { root.action("fullscreen"); return accept; }
            return reject;
        }
    VerticalLayout {
        bar := Rectangle {
            background: Theme.chrome;
            height: 42px;
            TouchArea {
                pointer-event(e) => {
                    if e.kind == PointerEventKind.down && e.button == PointerEventButton.left { root.drag(); }
                }
            }
            HorizontalLayout {
                padding-left: 8px;
                padding-top: 6px;
                padding-bottom: 6px;
                spacing: 2px;
                IconButton { glyph: "\u{E72B}"; label: "Quay lại"; usable: root.can-back; clicked => { root.action("back"); } }
                IconButton {
                    glyph: root.loading ? "\u{E711}" : "\u{E72C}";
                    label: root.loading ? "Dừng" : "Tải lại";
                    clicked => { root.action(root.loading ? "stop" : "reload"); }
                }
                rail := Rectangle {
                    horizontal-stretch: 1;
                    property <int> count: max(1, root.titles.length);
                    property <length> slot: count > 1 ? clamp((self.width - 240px) / (count - 1), 80px, 170px) : 0px;
                    property <length> wide: self.width - slot * (count - 1);
                    for title[i] in root.titles: Rectangle {
                        x: i < root.active ? i * rail.slot : rail.wide + (i - 1) * rail.slot;
                        width: rail.slot;
                        height: parent.height;
                        visible: i != root.active;
                        accessible-role: button;
                        accessible-label: title;
                        accessible-action-default => { root.action(i + ""); }
                        TouchArea { clicked => { root.action(i + ""); } }
                        Rectangle { x: 0px; y: (parent.height - 16px) / 2; width: 1px; height: 16px; background: Theme.rule; }
                        HorizontalLayout {
                            padding-left: 8px;
                            padding-right: 2px;
                            padding-top: 2px;
                            padding-bottom: 2px;
                            spacing: 6px;
                            Text {
                                text: root.playing[i] ? "\u{E767}" : "\u{E8A5}";
                                font-family: Theme.icons;
                                font-size: 13px;
                                vertical-alignment: center;
                                color: root.playing[i] ? Theme.accent : Theme.muted;
                            }
                            Text {
                                text: title;
                                font-size: 13px;
                                vertical-alignment: center;
                                overflow: elide;
                                horizontal-stretch: 1;
                                color: Theme.ink;
                            }
                            IconButton { width: 24px; height: 24px; glyph: "\u{E711}"; label: "Đóng " + title; clicked => { root.action("x" + i); } }
                        }
                    }
                    Rectangle {
                        x: root.active * rail.slot;
                        width: rail.wide;
                        height: parent.height;
                        background: Theme.field;
                        border-radius: 6px;
                        border-width: field.has-focus ? 2px : 0px;
                        border-color: Theme.accent;
                        HorizontalLayout {
                            padding-left: 10px;
                            padding-right: 3px;
                            spacing: 8px;
                            Text {
                                text: root.playing[root.active] ? "\u{E767}" : "\u{E8A5}";
                                font-family: Theme.icons;
                                font-size: 13px;
                                vertical-alignment: center;
                                color: Theme.accent;
                            }
                            field := TextInput {
                                single-line: true;
                                vertical-alignment: center;
                                horizontal-stretch: 1;
                                font-size: 14px;
                                color: Theme.ink;
                                selection-background-color: Theme.accent.with-alpha(0.35);
                                selection-foreground-color: Theme.ink;
                                accessible-label: "Địa chỉ";
                                accessible-role: text-input;
                                text <=> root.address;
                                accepted => { root.action("go"); }
                            }
                            if root.titles.length > 1 : IconButton {
                                width: 26px;
                                height: 26px;
                                y: (parent.height - 26px) / 2;
                                glyph: "\u{E711}";
                                label: "Đóng tab";
                                clicked => { root.action("close"); }
                            }
                        }
                    }
                }
                IconButton { glyph: "\u{E710}"; label: "Tab mới"; clicked => { root.action("new"); } }
                IconButton { glyph: "\u{E712}"; label: "Menu"; clicked => { menu.show(); } }
                Rectangle { width: 28px; }
                IconButton { width: 46px; height: 42px; border-radius: 0px; glyph: "\u{E921}"; label: "Thu nhỏ"; clicked => { root.action("minimize"); } }
                IconButton { width: 46px; height: 42px; border-radius: 0px; glyph: "\u{E922}"; label: "Phóng to"; clicked => { root.action("maximize"); } }
                IconButton { width: 46px; height: 42px; border-radius: 0px; glyph: "\u{E8BB}"; label: "Đóng cửa sổ"; danger: true; clicked => { root.action("close-window"); } }
            }
        }
        if root.failed : Rectangle {
            height: 40px;
            background: Theme.chrome;
            HorizontalLayout {
                padding-left: 14px;
                padding-right: 14px;
                spacing: 12px;
                Text { text: "Không tải được trang. Địa chỉ vẫn được giữ."; color: Theme.ink; font-size: 13px; vertical-alignment: center; horizontal-stretch: 1; }
                Button { text: "Thử lại"; accessible-label: "Thử lại"; clicked => { root.action("reload"); } }
            }
        }
        Rectangle {
            vertical-stretch: 1;
            background: root.painted ? root.canvas-background : Theme.paper;
            reader := ScrollView {
                width: parent.width;
                height: parent.height;
                content-width: self.visible-width;
                content-height: root.painted ? max(reader.visible-height,root.canvas-height * 1px + root.links.length*42px) : paper.preferred-height;
                if root.painted : Rectangle {
                    x: 0px;
                    y: 0px;
                    width: reader.visible-width;
                    height: max(root.canvas-height * 1px,reader.visible-height);
                    background: root.canvas-background;
                    clip: true;
                    for item in root.commands: Rectangle {
                        x: item.left * 1px;
                        y: item.top * 1px;
                        width: item.w * 1px;
                        height: item.h * 1px;
                        background: item.fill;
                        border-width: item.stroke * 1px;
                        border-color: item.ink;
                        if item.label != "" : TextInput {
                            text: item.label;
                            read-only: true;
                            color: item.ink;
                            font-size: item.size * 1px;
                            wrap: word-wrap;
                            vertical-alignment: top;
                        }
                    }
                }
                for url[idx] in root.links: Button {
                    visible: root.painted;
                    y: root.canvas-height*1px + idx*42px;
                    height: 38px;
                    width: reader.visible-width;
                    text: url;
                    clicked => {root.action("link-" + idx);}
                }
                paper := VerticalLayout {
                    visible: !root.painted;
                    width: reader.visible-width;
                    padding-left: max(24px,(self.width - 640px)/2);
                    padding-right: self.padding-left;
                    padding-top: 40px;
                    padding-bottom: 60px;
                    spacing: 22px;
                    TextInput {
                        text: root.heading;
                        read-only: true;
                        accessible-label: "Tiêu đề bài";
                        font-family: "Times New Roman";
                        font-size: 44px;
                        color: Theme.paper-ink;
                        wrap: word-wrap;
                    }
                    if root.heading != "" : Rectangle { height: 1px; background: #bccbc4; }
                    TextInput {
                        text: root.body;
                        read-only: true;
                        accessible-label: "Nội dung bài";
                        font-family: "Times New Roman";
                        font-size: 20px;
                        color: Theme.paper-ink;
                        wrap: word-wrap;
                    }
                    for target[i] in root.links: Button {
                        text: target;
                        accessible-label: target;
                        clicked => { root.action("link-" + i); }
                    }
                }
            }
        }
    }
    }
    Rectangle { border-width: 1px; border-color: Theme.rule; background: transparent; }
    if !root.maximized : Rectangle {
        Grip { x: 0px; y: 8px; width: 5px; height: parent.height - 16px; mouse-cursor: ew-resize; code: 0; grip(c) => { root.resize(c); } }
        Grip { x: parent.width - 5px; y: 8px; width: 5px; height: parent.height - 16px; mouse-cursor: ew-resize; code: 1; grip(c) => { root.resize(c); } }
        Grip { x: 8px; y: 0px; width: parent.width - 16px; height: 4px; mouse-cursor: ns-resize; code: 2; grip(c) => { root.resize(c); } }
        Grip { x: 8px; y: parent.height - 5px; width: parent.width - 16px; height: 5px; mouse-cursor: ns-resize; code: 3; grip(c) => { root.resize(c); } }
        Grip { x: 0px; y: 0px; width: 8px; height: 8px; mouse-cursor: nwse-resize; code: 4; grip(c) => { root.resize(c); } }
        Grip { x: parent.width - 8px; y: 0px; width: 8px; height: 8px; mouse-cursor: nesw-resize; code: 5; grip(c) => { root.resize(c); } }
        Grip { x: 0px; y: parent.height - 8px; width: 8px; height: 8px; mouse-cursor: nesw-resize; code: 6; grip(c) => { root.resize(c); } }
        Grip { x: parent.width - 8px; y: parent.height - 8px; width: 8px; height: 8px; mouse-cursor: nwse-resize; code: 7; grip(c) => { root.resize(c); } }
    }
    menu := PopupWindow {
        x: root.width - 280px; y: 44px;
        width: 270px;
        height: items.preferred-height + 14px;
        Rectangle {
            background: Theme.field;
            border-radius: 8px;
            border-width: 1px;
            border-color: Theme.rule;
            items := VerticalLayout {
                padding: 6px;
                spacing: 2px;
                if root.titles.length > 1 : VerticalLayout {
                    spacing: 2px;
                    for title[i] in root.titles: MenuItem { label: title; ticked: i == root.active; clicked => { menu.close(); root.action(i + ""); } }
                    Rectangle { height: 9px; Rectangle { y: 4px; height: 1px; background: Theme.rule; } }
                }
                MenuItem { label: "Tab mới"; clicked => { menu.close(); root.action("new"); } }
                MenuItem { label: "Mở lại tab vừa đóng"; usable: root.can-reopen; clicked => { menu.close(); root.action("reopen"); } }
                MenuItem { label: "Trang sau"; usable: root.can-forward; clicked => { menu.close(); root.action("forward"); } }
                MenuItem { label: root.exempt ? "Bật lọc cho trang này" : "Tắt lọc cho trang này"; usable: root.filter-available; clicked => { menu.close(); root.action("filter"); } }
                MenuItem { label: "Bài mẫu: Bến đò buổi sớm"; clicked => { menu.close(); root.action("sample"); } }
            }
        }
    }
 }
}
fn display(ui: &Browser, tab: &otherwise::tabs::Tab) {
    let exception = otherwise::renderer::exception(tab.page.address());
    ui.set_filter_available(
        exception.is_some() && !matches!(tab.article, Some(otherwise::renderer::State::Loading)),
    );
    ui.set_exempt(exception.unwrap_or_default());
    let (heading, body) = otherwise::content(tab);
    let color = |c: u32| slint::Color::from_argb_encoded(0xff000000 | c);
    let items: Vec<DrawItem> = tab
        .frame
        .iter()
        .flat_map(|f| &f.commands)
        .map(|c| DrawItem {
            left: c.rect.x,
            top: c.rect.y,
            w: c.rect.width,
            h: c.rect.height,
            ink: color(c.color),
            fill: c.fill.map(color).unwrap_or_default(),
            stroke: c.border,
            size: c.size,
            label: c.text.as_str().into(),
        })
        .collect();
    ui.set_canvas_background(color(
        tab.frame
            .as_ref()
            .and_then(|f| f.commands.first())
            .filter(|c| c.rect.x == 0. && c.rect.y == 0.)
            .and_then(|c| c.fill)
            .unwrap_or(0xffffff),
    ));
    use slint::Model;
    let current = ui.get_commands();
    if current.row_count() != items.len() {
        ui.set_commands(std::rc::Rc::new(slint::VecModel::from(items)).into());
    } else {
        for (i, item) in items.into_iter().enumerate() {
            if current.row_data(i).as_ref() != Some(&item) {
                current.set_row_data(i, item);
            }
        }
    }
    ui.set_canvas_height(tab.frame.as_ref().map_or(0., |f| f.height));
    ui.set_loading(tab.loading());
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
    let strip = tabs.show_strip();
    let titles: Vec<slint::SharedString> = if strip {
        tabs.items.iter().map(|t| t.page.label().into()).collect()
    } else {
        vec![]
    };
    ui.set_titles(titles.as_slice().into());
    let playing: Vec<bool> = tabs.items.iter().map(|t| t.media_active()).collect();
    ui.set_playing(playing.as_slice().into());
    ui.set_can_reopen(tabs.can_reopen());
    ui.set_active(tabs.active as i32);
}
fn native_handle(ui: &Browser) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    ui.window()
        .window_handle()
        .window_handle()
        .ok()
        .and_then(|h| match h.as_raw() {
            RawWindowHandle::Win32(win) => Some(win.hwnd.get()),
            _ => None,
        })
}
fn main() -> Result<(), slint::PlatformError> {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--renderer")) {
        if otherwise::renderer::worker().is_err() {
            std::process::exit(2);
        }
        return Ok(());
    }
    let profile_root = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or_else(|| slint::PlatformError::Other("Thiếu thư mục dữ liệu Windows".into()))?
        .join("Otherwise");
    std::fs::create_dir_all(&profile_root)
        .map_err(|_| slint::PlatformError::Other("Không tạo được thư mục hồ sơ".into()))?;
    let profile = otherwise::profile::HostProfile::open(&profile_root).map_err(|_| {
        slint::PlatformError::Other("Hồ sơ đang được sử dụng hoặc không đọc được".into())
    })?;
    let ui = Browser::new()?;
    ui.show()?;
    let hwnd = native_handle(&ui);
    otherwise::renderer::install_authenticator(std::sync::Arc::new(
        otherwise::webauthn::WindowsAuthenticator::new(hwnd),
    ));
    let mut tabs = Tabs::new();
    refresh(&ui, &mut tabs);
    let weak = ui.as_weak();
    let moving = ui.as_weak();
    let last_press = std::cell::Cell::new(None::<std::time::Instant>);
    ui.on_drag(move || {
        let Some(ui) = moving.upgrade() else { return };
        // The native move loop swallows the second click, so detect double-clicks here.
        let now = std::time::Instant::now();
        let double = last_press
            .replace(Some(now))
            .is_some_and(|t| now.duration_since(t) < std::time::Duration::from_millis(400));
        if double {
            last_press.set(None);
            ui.window().set_maximized(!ui.window().is_maximized());
        } else if let Some(handle) = native_handle(&ui) {
            winchrome::begin_move(handle);
        }
    });
    let sizing = ui.as_weak();
    ui.on_resize(move |code| {
        if let (Some(edge), Some(handle)) = (
            winchrome::Edge::from_code(code),
            sizing.upgrade().as_ref().and_then(native_handle),
        ) {
            winchrome::begin_resize(handle, edge);
        }
    });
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
                if i == active
                    && let Some(ui) = window.upgrade()
                    && tab.update_layout(ui.get_viewport().round())
                {
                    let position = if ui.get_canvas_height() > 0. {
                        ui.get_offset()
                    } else {
                        tab.scroll
                    };
                    display(&ui, tab);
                    ui.invoke_restore(position);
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
    let closing = tabs.clone();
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
            "filter" if ui.get_filter_available() => {
                otherwise::renderer::toggle_exception(tab.page.address());
                tab.reload();
            }
            "reload" => tab.reload(),
            "stop" => tab.stop_loading(),
            "fullscreen" => {
                ui.window().set_fullscreen(!ui.window().is_fullscreen());
                return;
            }
            "minimize" => {
                ui.window().set_minimized(true);
                return;
            }
            "maximize" => {
                ui.window().set_maximized(!ui.window().is_maximized());
                return;
            }
            "reopen" => {
                tabs.reopen();
            }
            "close-window" => {
                let _ = ui.hide();
                return;
            }
            "new" => tabs.add(),
            "cycle" => tabs.cycle(),
            "close" => {
                let active = tabs.active;
                if tabs.close(active) {
                    let _ = ui.hide();
                    return;
                }
            }
            s if s.starts_with('x') => {
                if let Ok(i) = s[1..].parse()
                    && tabs.close(i)
                {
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
    let result = ui.run();
    monitor.stop();
    closing.borrow_mut().items.clear();
    profile
        .finish()
        .map_err(|_| slint::PlatformError::Other("Không lưu được hồ sơ".into()))?;
    result
}
