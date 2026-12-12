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

    in property <string> heading;
    in property <string> body;
    out property <float> offset: -reader.content-y / 1px;
    out property <float> limit: max(0px,reader.content-height - reader.visible-height) / 1px;
    public function restore(pos:float) { reader.content-y = -min(pos, root.limit)*1px; }
    callback action(string);
    forward-focus: field;
    FocusScope {
        capture-key-pressed(e) => {
            if e.modifiers.control && e.text == "l" { field.focus(); field.select-all(); return accept; }
            if e.modifiers.alt && e.text == Key.LeftArrow { root.action("back"); return accept; }
            if e.modifiers.alt && e.text == Key.RightArrow { root.action("forward"); return accept; }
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
            }
        }
    }
    }
    menu := PopupWindow {
        x: root.width - 215px; y: 50px;
        width: 205px; height: 52px;
        VerticalLayout {
            padding: 6px;
            Button { text: "Bến đò buổi sớm"; clicked => { menu.close(); root.action("sample"); } }
        }
    }
 }
}
fn refresh(ui: &Browser, tabs: &mut Tabs) {
    let tab = tabs.current();
    let (heading, body) = otherwise::content(tab.page);
    ui.set_heading(heading.into());
    ui.set_body(body.into());
    ui.invoke_restore(tab.scroll);
    ui.set_can_back(tab.back_enabled());
    ui.set_can_forward(tab.forward_enabled());
    ui.set_address(tab.draft.as_str().into());
}
fn main() -> Result<(), slint::PlatformError> {
    let ui = Browser::new()?;
    let mut tabs = Tabs::new();
    refresh(&ui, &mut tabs);
    let weak = ui.as_weak();
    ui.on_action(move |cmd| {
        let Some(ui) = weak.upgrade() else { return };
        let tab = tabs.current();
        tab.draft = ui.get_address().to_string();
        tab.save_scroll(ui.get_offset(), ui.get_limit());
        match cmd.as_str() {
            "go" => tab.submit(),
            "sample" => tab.navigate(otherwise::tabs::SAMPLE),
            "back" => tab.step(false),
            "forward" => tab.step(true),
            "reload" => tab.navigate(tab.page.address()),
            _ => return,
        }
        refresh(&ui, &mut tabs);
    });
    ui.run()
}
