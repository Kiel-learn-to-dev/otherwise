#![windows_subsystem = "windows"]
use otherwise::tabs::Tabs;

slint::slint! {
 #[edition = "1.19"]
 import { Palette, Button, LineEdit, ScrollView } from "std-widgets.slint";
 component Tool inherits Button {
    min-width: 38px;
    max-width: 44px;
 }
 export struct DrawItem { left:float, top:float, w:float, h:float, ink:color, fill:color, stroke:float, size:float, label:string }
 export component Browser inherits Window {
    in property <[DrawItem]> commands;
    in property <float> canvas-height;
    in property <color> canvas-background;
    out property <float> viewport: reader.visible-width / 1px;
    private property <bool> painted: root.canvas-height > 0;
    title: "Otherwise";
    preferred-width: 820px;
    preferred-height: 540px;
    background: Palette.background;
    in property <bool> filter-available;
    in property <bool> exempt;
    in property <bool> can-back;
    in property <bool> can-forward;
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
            if e.text == Key.F11 { root.action("fullscreen"); return accept; }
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
                Button {
                    text: root.loading ? "Dừng" : "Tải lại";
                    accessible-label: root.loading ? "Dừng" : "Tải lại";
                    clicked => { root.action(root.loading ? "stop" : "reload"); }
                }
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
                Tool { text: "—"; accessible-label: "Thu nhỏ"; clicked => { root.action("minimize"); } }
                Tool { text: "□"; accessible-label: "Phóng to"; clicked => { root.action("maximize"); } }
                Tool { text: "×"; accessible-label: "Đóng cửa sổ"; clicked => { root.action("close-window"); } }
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
                padding-left: max(24px,(self.width - 600px)/2);
                padding-right: self.padding-left;
                padding-top: 46px;
                padding-bottom: 60px;
                spacing: 22px;
                TextInput {
                    text: root.heading;
                    read-only: true;
                    accessible-label: "Tiêu đề bài";
                    font-size: 32px;
                    font-weight: 700;
                    wrap: word-wrap;
                }
                TextInput {
                    text: root.body;
                    read-only: true;
                    accessible-label: "Nội dung bài";
                    font-size: 19px;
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
    menu := PopupWindow {
        x: root.width - 215px; y: 50px;
        width: 205px; height: 170px;
        VerticalLayout {
            padding: 6px;
            Button { enabled: root.filter-available; text: root.exempt ? "Bật lọc cho trang này" : "Tắt lọc cho trang này"; clicked => { menu.close(); root.action("filter"); } }
            Button { text: "Tab mới"; clicked => { menu.close(); root.action("new"); } }
            Button { text: "Đóng tab"; clicked => { menu.close(); root.action("close"); } }
            Button { text: "Bến đò buổi sớm"; clicked => { menu.close(); root.action("sample"); } }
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
    let hwnd = {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        ui.window()
            .window_handle()
            .window_handle()
            .ok()
            .and_then(|h| match h.as_raw() {
                RawWindowHandle::Win32(win) => Some(win.hwnd.get()),
                _ => None,
            })
    };
    otherwise::renderer::install_authenticator(std::sync::Arc::new(
        otherwise::webauthn::WindowsAuthenticator::new(hwnd),
    ));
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
