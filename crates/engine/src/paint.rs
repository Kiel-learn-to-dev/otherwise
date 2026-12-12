use crate::{
    dom::Document,
    layout::{self, Rect},
};

#[derive(Debug, Clone, PartialEq)]
pub struct Command {
    pub rect: Rect,
    pub color: u32,
    pub fill: Option<u32>,
    pub border: f32,
    pub size: f32,
    pub text: String,
}
#[derive(Debug, Clone, PartialEq)]
pub struct List {
    pub width: f32,
    pub height: f32,
    pub commands: Vec<Command>,
}
impl List {
    pub fn visible(&self, top: f32, height: f32) -> impl Iterator<Item = &Command> {
        self.commands.iter().filter(move |c| {
            top.is_finite()
                && height.is_finite()
                && height > 0.
                && c.rect.y < top + height
                && c.rect.y + c.rect.height > top
        })
    }
}
pub fn build(d: &Document, width: f32) -> Option<List> {
    let boxes = layout::layout(d, width)?;
    let mut height = 0f32;
    let mut commands = Vec::new();
    for b in boxes {
        let s = b.style;
        height = height.max(b.rect.y + b.rect.height);
        if b.rect.width <= 0.
            || b.rect.height <= 0.
            || (s.background.is_none() && s.border == 0. && b.text.is_empty())
        {
            continue;
        }
        if commands.len() >= 4096 {
            return None;
        }
        commands.push(Command {
            rect: b.rect,
            color: s.color,
            fill: s.background,
            border: s.border,
            size: s.size,
            text: b.text,
        });
    }
    Some(List {
        commands,
        width,
        height,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stacking_and_scroll_clip() {
        let doc = crate::parse(include_str!("../../../tests/fixtures/paint.html")).unwrap();
        let list = build(&doc, 500.).unwrap();
        assert_eq!(list.commands[0].fill, Some(0xfffaf0));
        assert_eq!(list.commands[1].border, 2.);
        let heading = &list.commands[2];
        assert!(heading.text.contains("bên sông"));
        assert_eq!(heading.color, 0x175e4e);
        assert!(!list.visible(list.height + 1., 100.).any(|_| true));
        assert_eq!(
            list.visible(heading.rect.y, 1.).last().unwrap().text,
            heading.text
        );
        assert!(list.visible(f32::NAN, 1.).next().is_none());
    }
}
