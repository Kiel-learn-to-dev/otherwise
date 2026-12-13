#![windows_subsystem = "windows"]
use otherwise::tabs::Tabs;

slint::slint! {
 #[edition = "1.19"]
 import { Palette, Button, ScrollView } from "std-widgets.slint";
 global Theme {
    in-out property <int> mode: 0;
    out property <bool> dark: mode == 2 || (mode == 0 && Palette.color-scheme == ColorScheme.dark);
    out property <color> chrome: dark ? #19231f : #eaf0ed;
    out property <color> hover: dark ? #3d4a45 : #d8e2dd;
    out property <color> ink: dark ? #f6f9f7 : #1b3029;
    out property <color> muted: dark ? #c5d1cb : #394e46;
    out property <color> rule: dark ? #51635a : #bccbc4;
    out property <color> field: dark ? #34413c : #ffffff;
    out property <color> accent: dark ? #92e3bf : #00674b;
    out property <color> paper: #fffdf7;
    out property <color> paper-ink: #182d26;
    out property <string> icons: "Segoe MDL2 Assets";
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
 export struct DrawItem { token:int,  left:float, top:float, w:float, h:float, ink:color, fill:color, stroke:float, size:float, label:string }
 export component Browser inherits Window {
    in-out property <bool> settings-open;
    in-out property <int> theme-mode <=> Theme.mode;
    in-out property <int> zoom-percent: 100;
    in property <float> draw-top;
    in property <float> draw-height;
    out property <float> page-height: reader.visible-height / 1px;
    private property <float> zoom: zoom-percent / 100;
    in property <[DrawItem]> commands;
    in property <float> canvas-height;
    in property <color> canvas-background;
    out property <float> viewport: reader.visible-width / 1px / root.zoom;
    private property <bool> painted: root.canvas-height > 0;
    out property <length> address-width: field.width;
    out property <length> address-left: rail.x + site.x;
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
    in property <bool> limited;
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
            if e.text == Key.Escape && root.settings-open { root.settings-open=false; return accept; }
            if e.modifiers.control && e.text == "," { root.settings-open=!root.settings-open; return accept; }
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
                x: 0px;
                width: parent.width;
                padding-left: 8px;
                alignment: stretch;
                spacing: 2px;
                IconButton { y: 6px; width: root.width < 650px ? 30px : 36px; glyph: "\u{E72B}"; label: "Quay lại"; usable: root.can-back; clicked => { root.action("back"); } }
                IconButton {
                    y: 6px; width: root.width < 650px ? 30px : 36px;
                    glyph: root.loading ? "\u{E711}" : "\u{E72C}";
                    label: root.loading ? "Dừng" : "Tải lại";
                    clicked => { root.action(root.loading ? "stop" : "reload"); }
                }
                rail := Rectangle {
                    horizontal-stretch: 1;
                    property <int> count: max(1, root.titles.length);
                    y: 6px;
                    height: 30px;
                    min-width: 0px;
                    clip: true;
                    property <bool> compact: self.width < 224px + (count - 1) * 148px;
                    property <int> shown: min(count - 1, max(0, floor((self.width - 204px) / 40px)));
                    property <int> first: clamp(root.active - floor(shown / 2), 0, count - 1 - shown);
                    property <length> slot: compact ? 40px : min(170px, (self.width - 224px) / max(1, shown));
                    property <length> wide: max(0px, self.width - slot * shown);
                    for title[i] in root.titles: Rectangle {
                        x: (i - rail.first) * rail.slot + (i < root.active ? 0px : rail.wide - rail.slot);
                        width: rail.slot;
                        height: parent.height;
                        visible: i != root.active && i >= rail.first && i <= rail.first + rail.shown;
                        accessible-role: button;
                        accessible-label: title;
                        accessible-action-default => { root.action(i + ""); }
                        TouchArea { clicked => { root.action(i + ""); } }
                        Rectangle { x: 0px; y: (parent.height - 16px) / 2; width: 1px; height: 16px; background: Theme.rule; }
                        HorizontalLayout {
                            padding-left: rail.compact ? 13px : 8px;
                            padding-right: 2px;
                            padding-top: 2px;
                            padding-bottom: 2px;
                            spacing: 6px;
                            Text {
                                text: root.playing[i] ? "\u{E767}" : "\u{E774}";
                                font-family: Theme.icons;
                                font-size: 13px;
                                vertical-alignment: center;
                                color: root.playing[i] ? Theme.accent : Theme.muted;
                            }
                            if !rail.compact : Text {
                                text: title;
                                font-size: 13px;
                                vertical-alignment: center;
                                overflow: elide;
                                horizontal-stretch: 1;
                                color: Theme.ink;
                            }
                            if !rail.compact : IconButton { width: 24px; height: 24px; glyph: "\u{E711}"; label: "Đóng " + title; clicked => { root.action("x" + i); } }
                        }
                    }
                    site := Rectangle {
                        x: (root.active - rail.first) * rail.slot;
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
                                text: root.playing[root.active] ? "\u{E767}" : "\u{E774}";
                                font-family: Theme.icons;
                                font-size: 13px;
                                vertical-alignment: center;
                                color: Theme.accent;
                            }
                            field := TextInput {
                                min-width: 0px;
                                if root.address == "" : Text {
                                    text: "Nhập địa chỉ hoặc tìm kiếm";
                                    color: Theme.muted;
                                    font-size: 13px;
                                    vertical-alignment: center;
                                    overflow: elide;
                                }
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
                IconButton { y: 6px; width: root.width < 650px ? 30px : 36px; glyph: "\u{E710}"; label: "Tab mới"; clicked => { root.action("new"); } }
                IconButton { y: 6px; width: root.width < 650px ? 30px : 36px; glyph: "\u{E713}"; label: "Cài đặt"; clicked => { root.settings-open=!root.settings-open; } }
                IconButton { y: 6px; width: root.width < 650px ? 30px : 36px; glyph: "\u{E712}"; label: "Menu"; clicked => { menu.show(); } }
                Rectangle { width: root.width < 650px ? 14px : 28px; }
                IconButton { width: root.width < 650px ? 36px : 46px; height: 42px; border-radius: 0px; glyph: "\u{E921}"; label: "Thu nhỏ"; clicked => { root.action("minimize"); } }
                IconButton { width: root.width < 650px ? 36px : 46px; height: 42px; border-radius: 0px; glyph: "\u{E922}"; label: "Phóng to"; clicked => { root.action("maximize"); } }
                IconButton { width: root.width < 650px ? 36px : 46px; height: 42px; border-radius: 0px; glyph: "\u{E8BB}"; label: "Đóng cửa sổ"; danger: true; clicked => { root.action("close-window"); } }
            }
        }
        if root.limited : Rectangle {
            background: Theme.chrome;
            height: 56px;
            Text {
                x: 16px;
                width: parent.width - 32px;
                vertical-alignment: center;
                wrap: word-wrap;
                color: Theme.ink;
                font-size: 13px;
                text: "Otherwise chưa hiển thị được nội dung tương tác của trang này. Bên dưới là thông tin và liên kết từ HTML.";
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
                content-height: root.painted ? max(reader.visible-height,root.canvas-height * 1px) : paper.preferred-height;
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
                        if item.label != "" && item.token == 0 : TextInput {
                            text: item.label;
                            read-only: true;
                            color: item.ink;
                            font-size: item.size * 1px;
                            wrap: word-wrap;
                            vertical-alignment: top;
                        }
                        if item.token > 0 : Rectangle {
                            accessible-role: button;
                            accessible-label: item.label;
                            accessible-action-default => { root.action("activate-" + item.token); }
                            background: hit.has-hover ? Theme.accent.with-alpha(0.12) : transparent;
                            Text {
                                horizontal-alignment: left;
                                text: item.label;
                                color: item.ink;
                                font-size: item.size * 1px;
                                wrap: word-wrap;
                                vertical-alignment: top;
                            }
                            hit := TouchArea {
                                mouse-cursor: pointer;
                                clicked => { root.action("activate-" + item.token); }
                            }
                        }
                    }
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
    if root.settings-open : Rectangle {
        x: 0px; y: 42px;
        width: root.width; height: root.height - 42px;
        background: #10211d40;
        TouchArea { clicked => {root.settings-open=false;} }
        Rectangle {
            width: 354px; height: 256px;
            x: parent.width - self.width - 12px; y: 5px;
            background: Theme.field;
            border-radius: 10px;
            border-width: 1px;
            border-color: Theme.rule;
            TouchArea {}
            VerticalLayout {
                padding: 16px;
                spacing: 10px;
                HorizontalLayout {
                    Text {text:"Cài đặt"; color:Theme.ink; font-size:20px; font-weight:600; vertical-alignment:center; horizontal-stretch:1;}
                    IconButton {glyph:"\u{E711}"; label:"Đóng cài đặt"; clicked=>{root.settings-open=false;}}
                }
                Text {text:"Giao diện trình duyệt"; color:Theme.muted; font-size:13px;}
                HorizontalLayout {
                    spacing: 4px;
                    for option[i] in ["Hệ thống","Sáng","Tối"]: Rectangle {
                        height: 34px; border-radius: 6px;
                        background: root.theme-mode==i ? Theme.accent : Theme.chrome;
                        accessible-role: button;
                        accessible-label: option;
                        accessible-action-default => {root.theme-mode=i;}
                        Text {text:option; font-size:13px; color:root.theme-mode==i ? Theme.chrome : Theme.ink; horizontal-alignment:center;vertical-alignment:center;}
                        TouchArea {clicked=>{root.theme-mode=i;}}
                    }
                }
                HorizontalLayout {
                    Text {text:"Thu phóng trang"; font-size:13px; color:Theme.ink; vertical-alignment:center; horizontal-stretch:1;}
                    IconButton {glyph:"\u{E738}";label:"Thu nhỏ trang";usable:root.zoom-percent>70;clicked=>{root.zoom-percent -= 10;}}
                    Text {width:50px; text:root.zoom-percent+"%"; color:Theme.ink; font-size:14px;vertical-alignment:center;horizontal-alignment:center;}
                    IconButton {glyph:"\u{E710}";label:"Phóng to trang";usable:root.zoom-percent<180;clicked=>{root.zoom-percent += 10;}}
                }
                Rectangle {height:1px;background:Theme.rule;}
                MenuItem {label:"Khôi phục giao diện và thu phóng mặc định"; clicked=>{root.theme-mode=0;root.zoom-percent=100;}}
            }
        }
    }
    menu := PopupWindow {
        x: root.width - 280px; y: 44px;
        width: 270px;
        height: min(root.height - 52px, items.preferred-height + 14px);
        Rectangle {
            background: Theme.field;
            border-radius: 8px;
            border-width: 1px;
            border-color: Theme.rule;
            ScrollView {
              content-height: items.preferred-height;
              content-width: self.visible-width;
              items := VerticalLayout {
                width: parent.visible-width;
                padding: 6px;
                spacing: 2px;
                MenuItem {label:"Cài đặt"; clicked=>{menu.close();root.settings-open=true;}}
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
}
fn paint_visible(ui:&Browser,tab:&otherwise::tabs::Tab,top:f32){
    let zoom=ui.get_zoom_percent() as f32 / 100.;
    let height=ui.get_page_height().max(320.);
    ui.set_draw_top(top);
    ui.set_draw_height(height);
    let color = |c: u32| slint::Color::from_argb_encoded(0xff000000 | c);
    let items: Vec<DrawItem> = tab
        .frame
        .iter()
        .flat_map(|f| f.visible((top-height)/zoom,3.*height/zoom))
        .map(|c| DrawItem {
            token:c.action as i32,
            left: c.rect.x*zoom,
            top: c.rect.y*zoom,
            w: c.rect.width*zoom,
            h: c.rect.height*zoom,
            ink: color(c.color),
            fill: c.fill.map(color).unwrap_or_default(),
            stroke: c.border*zoom,
            size: c.size*zoom,
            label: c.text.as_str().into(),
        })
        .collect();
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
}
fn display(ui: &Browser, tab: &otherwise::tabs::Tab) {
    let exception = otherwise::renderer::exception(tab.page.address());
    ui.set_filter_available(
        exception.is_some() && !matches!(tab.article, Some(otherwise::renderer::State::Loading)),
    );
    ui.set_exempt(exception.unwrap_or_default());
    let (heading, body) = otherwise::content(tab);
    let zoom=ui.get_zoom_percent() as f32 / 100.;
    let top=if ui.get_canvas_height()>0.{ui.get_offset()}else{tab.scroll};
    paint_visible(ui,tab,top);
    let color = |c: u32| slint::Color::from_argb_encoded(0xff000000 | c);
    ui.set_canvas_background(color(
        tab.frame
            .as_ref()
            .and_then(|f| f.commands.first())
            .filter(|c| c.rect.x == 0. && c.rect.y == 0.)
            .and_then(|c| c.fill)
            .unwrap_or(0xffffff),
    ));
    let has_text=tab.frame.as_ref().is_some_and(|f| f.commands.iter().any(|c|!c.text.trim().is_empty()));
    let links = if has_text {Vec::new()} else {tab.links()};
    let limited = tab.frame.is_some() && !has_text
        && (!body.trim().is_empty() || !links.is_empty() || heading != "Trang web");
    ui.set_limited(limited);
    ui.set_canvas_height(if limited {
        0.
    } else {
        tab.frame.as_ref().map_or(0., |f| f.height*zoom)
    });
    ui.set_loading(tab.loading());
    ui.set_failed(matches!(
        tab.article,
        Some(otherwise::renderer::State::Failed | otherwise::renderer::State::Network(_))
    ));
    let links: Vec<slint::SharedString> = links.into_iter().map(Into::into).collect();
    ui.set_links(links.as_slice().into());
    ui.set_heading(heading.into());
    ui.set_body(if has_text { "".into() } else {body.into()});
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
    let settings_path=profile_root.join("appearance.json");
    if let Ok(bytes)=std::fs::read(&settings_path)
        && let Ok((mode @ 0..=2,zoom @ 70..=180))=serde_json::from_slice::<(i32,i32)>(&bytes)
        && zoom%10==0 {
            ui.set_theme_mode(mode);
            ui.set_zoom_percent(zoom);
    }
    ui.show()?;
    ui.invoke_focus_address();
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
    let launch_exe=exe.clone();
    let window = ui.as_weak();
    monitor.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(32),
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
                    if tab.article.is_none() {
                        tab.start_navigation(&launch_exe);
                        ui.set_address(tab.draft.as_str().into());
                        ui.set_can_back(tab.back_enabled());
                        ui.set_can_forward(tab.forward_enabled());
                        display(&ui,tab);
                        ui.invoke_restore(0.);
                        continue;
                    }
                    let position = if ui.get_canvas_height() > 0. || ui.get_limited() {
                        ui.get_offset()
                    } else {
                        tab.scroll
                    };
                    display(&ui, tab);
                    ui.invoke_restore(position);
                }
                if i==active && let Some(ui)=window.upgrade() && ui.get_canvas_height()>0. &&
                    ((ui.get_offset()-ui.get_draw_top()).abs()>ui.get_draw_height()*0.5 || ui.get_page_height()>ui.get_draw_height()*1.3) {
                    paint_visible(&ui,tab,ui.get_offset());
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
        ui.set_settings_open(false);
        let tab = tabs.current();
        tab.draft = ui.get_address().to_string();
        if !matches!(tab.article, Some(otherwise::renderer::State::Loading)) {
            tab.save_scroll(ui.get_offset(), ui.get_limit());
        }
        match cmd.as_str() {
            s if s.starts_with("activate-") => {
                if let Ok(id)=s[9..].parse(){tab.activate(id);}
                return;
            }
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
        tabs.current().start_navigation(&exe);
        refresh(&ui, &mut tabs);
        if cmd == "new" {
            ui.invoke_focus_address();
        }
    });
    let result = ui.run();
    monitor.stop();
    closing.borrow_mut().items.clear();
    otherwise::renderer::finish_cleanup();
    let appearance=serde_json::to_vec(&(ui.get_theme_mode(),ui.get_zoom_percent())).unwrap();
    let saved=std::fs::write(settings_path,appearance);
    profile
        .finish()
        .map_err(|_| slint::PlatformError::Other("Không lưu được hồ sơ".into()))?;
    saved.map_err(|_|slint::PlatformError::Other("Không lưu được cài đặt giao diện".into()))?;
    result
}

#[test]
fn address_remains_usable_across_tab_counts() {
    use i_slint_backend_testing::{TestingBackend, TestingBackendOptions};
    slint::platform::set_platform(Box::new(TestingBackend::new(TestingBackendOptions {
        renderer_name: Some("software".into()),
        ..Default::default()
    })))
    .unwrap();
    let ui = Browser::new().unwrap();
    ui.show().unwrap();
    ui.invoke_focus_address();
    for w in [520., 720., 1100., 1600.] {
        ui.window().set_size(slint::LogicalSize::new(w, 480.));
        let mut tabs = Tabs::new();
        for n in 1..=25 {
            for i in [0, n / 2, n - 1] {
                tabs.select(i);
                tabs.current().draft = "https://youtube.com/".to_owned() + &"a".repeat(300);
                refresh(&ui, &mut tabs);
                if (w == 520. && n == 12 || w == 1100. && n == 4) && i == n - 1 {
                    let buf = ui.window().take_snapshot().unwrap();
                    assert_eq!(buf.width(), w as u32);
                    // The focused address border is inset equally from both bar edges.
                    let pixel = |y: usize| {
                        buf.as_slice()[y * w as usize + ui.get_address_left() as usize + 10]
                    };
                    assert_eq!(pixel(2), pixel(39));
                    assert_ne!(pixel(7), pixel(2));
                }
                let x = ui.get_address_left();
                let width = ui.get_address_width();
                assert!(
                    x >= 70.
                        && width >= 100.
                        && x + width <= w - (if w < 650. { 195. } else { 237. }),
                    "w={w} tabs={n} active={i} x={x} width={width}"
                );
            }
            tabs.add();
        }
    }
}

#[test]
fn keyboard_navigation_from_blank_tab() {
    use slint::platform::{Key, WindowEvent};
    i_slint_backend_testing::init_no_event_loop();
    let ui = Browser::new().unwrap();
    ui.show().unwrap();
    refresh(&ui, &mut Tabs::new());
    ui.invoke_focus_address();
    let actions = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let log = actions.clone();
    ui.on_action(move |cmd| log.borrow_mut().push(cmd.to_string()));
    let press = |text: slint::SharedString| {
        ui.window()
            .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        ui.window()
            .dispatch_event(WindowEvent::KeyReleased { text });
    };
    for c in "youtube.com".chars() {
        press(c.to_string().into());
    }
    assert_eq!(ui.get_address(), "youtube.com");
    assert!(actions.borrow().is_empty());
    press(Key::Return.into());
    ui.window().dispatch_event(WindowEvent::KeyPressed {
        text: Key::Control.into(),
    });
    press("t".into());
    press("w".into());
    ui.window().dispatch_event(WindowEvent::KeyReleased {
        text: Key::Control.into(),
    });
    assert_eq!(&*actions.borrow(), &["go", "new", "close"]);
}

#[test]
fn empty_paint_shows_html_then_switches_to_rendered_text() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = Browser::new().unwrap();
    ui.show().unwrap();
    let mut tab = otherwise::tabs::Tab::default();
    tab.navigate("https://www.youtube.com/");
    tab.article = Some(otherwise::renderer::State::Ready(
        "YouTube".into(),
        "Description".into(),
        vec!["/feed".into()],
    ));
    tab.frame = Some(engine::paint::build(&engine::parse("<main></main>").unwrap(), 600.).unwrap());
    display(&ui, &tab);
    assert!(ui.get_limited());
    assert_eq!(ui.get_heading(), "YouTube");
    assert_eq!(ui.get_body(), "Description");
    assert_eq!(ui.get_canvas_height(), 0.);
    tab.frame = Some(engine::paint::build(&engine::parse("<p>Loaded</p>").unwrap(), 600.).unwrap());
    display(&ui, &tab);
    assert!(!ui.get_limited());
    assert!(ui.get_canvas_height() > 0.);
}

#[test]
#[ignore]
fn inspect_pages(){
 use i_slint_backend_testing::{TestingBackend,TestingBackendOptions};
 slint::platform::set_platform(Box::new(TestingBackend::new(TestingBackendOptions{renderer_name:Some("software".into()),..Default::default()}))).unwrap();
 let ui=Browser::new().unwrap();ui.show().unwrap();ui.window().set_size(slint::LogicalSize::new(960.,550.));
 let mut tabs=Tabs::new();
 for host in ["example.com","vnexpress.net","tuoitre.vn","www.google.com"] {
  let tab=tabs.current();
  tab.navigate(host);
  tab.ensure_renderer(&std::env::current_dir().unwrap().join("../../dist/otherwise-win64/otherwise.exe"));
  let start=std::time::Instant::now();
  while start.elapsed().as_secs()<34 {
   tab.poll();tab.update_layout(944.);
   if tab.frame.is_some()||(!tab.loading()&&!matches!(tab.article,Some(otherwise::renderer::State::Ready(..)))) {break}
   std::thread::sleep(std::time::Duration::from_millis(20));
  }
  let now=std::time::Instant::now();
  refresh(&ui,&mut tabs);
  ui.set_settings_open(host=="example.com");
  let buf=ui.window().take_snapshot().unwrap();
  eprintln!("{host} draw={:?} height={} viewport={}",now.elapsed(),ui.get_canvas_height(),ui.get_viewport());
  let mut bmp=b"BM".to_vec();
  for u in [54+4*buf.width()*buf.height(),0,54,40,buf.width(),buf.height(),(32<<16)+1,0,0,0,0,0,0] {bmp.extend(u.to_le_bytes());}
  for row in buf.as_slice().chunks(buf.width() as usize).rev() {for p in row {bmp.extend([p.b,p.g,p.r,255]);}}
  std::fs::write(format!("../../target/look-{host}.bmp"),bmp).unwrap();
 }
}

#[test]
fn settings_and_document_receive_pointer_clicks() {
    use slint::platform::{WindowEvent,PointerEventButton};
    i_slint_backend_testing::init_no_event_loop();
    let ui=Browser::new().unwrap();
    ui.show().unwrap();
    ui.window().set_size(slint::LogicalSize::new(960.,550.));
    let mut tabs=Tabs::new();
    let tab=tabs.current();
    tab.navigate("https://example.com/");
    tab.article=Some(otherwise::renderer::State::Ready("Test".into(),"Ready".into(),vec![]));
    tab.frame=Some(engine::paint::build_interactive(&engine::parse("<a href='/next'>Open</a>").unwrap(),960.,|_|7).unwrap());
    refresh(&ui,&mut tabs);
    let actions=std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let log=actions.clone();
    ui.on_action(move |cmd|log.borrow_mut().push(cmd.to_string()));
    let click=|x,y|{
        let position=slint::LogicalPosition::new(x,y);
        let button=PointerEventButton::Left;
        ui.window().dispatch_event(WindowEvent::PointerPressed{position,button});
        ui.window().dispatch_event(WindowEvent::PointerReleased{position,button});
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(200));
    };
    click(730.,21.);
    assert!(ui.get_settings_open());
    click(886.,176.);
    assert_eq!(ui.get_theme_mode(),2);
    click(914.,220.);
    assert_eq!(ui.get_zoom_percent(),110);
    click(914.,77.);
    assert!(!ui.get_settings_open());
    click(24.,54.);
    click(692.,21.);
    assert_eq!(&*actions.borrow(), &["activate-7","new"]);
}
