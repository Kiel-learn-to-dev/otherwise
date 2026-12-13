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
    pub action: u32,
}
#[derive(Debug, Clone, PartialEq)]
pub struct List {
    pub width: f32,
    pub height: f32,
    pub commands: Vec<Command>,
}
#[derive(Default)]
pub struct Damage {
    pub rows: Vec<usize>,
    pub regions: Vec<Rect>,
}
impl List {
    pub fn update(&mut self, next: Self) -> Damage {
        let mut damage = Damage::default();
        if self.width != next.width || self.height != next.height {
            damage.regions.push(Rect {
                x: 0.,
                y: 0.,
                width: self.width.max(next.width),
                height: self.height.max(next.height),
            });
        }
        self.width = next.width;
        self.height = next.height;
        let len = next.commands.len();
        for (i, cmd) in next.commands.into_iter().enumerate() {
            if self.commands.get(i) == Some(&cmd) {
                continue;
            }
            damage.rows.push(i);
            damage.regions.push(cmd.rect);
            if let Some(old) = self.commands.get_mut(i) {
                damage.regions.push(old.rect);
                *old = cmd;
            } else {
                self.commands.push(cmd);
            }
        }
        for (idx, cmd) in self.commands.drain(len..).enumerate() {
            damage.regions.push(cmd.rect);
            damage.rows.push(len + idx);
        }
        damage
    }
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
    build_interactive(d,width,|_|0)
}
pub fn build_interactive(d:&Document,width:f32,mut register:impl FnMut(crate::dom::Handle)->u32)->Option<List>{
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
            break;
        }
        commands.push(Command {
            rect: b.rect,
            color: s.color,
            fill: s.background,
            border: s.border,
            size: s.size,
            action:d.control(b.handle).map(&mut register).unwrap_or(0),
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

#[test]
fn repaint_matches_rebuild() {
    let mut doc =
        crate::parse("<style>.red{color:#f00}</style><p>giữ nguyên</p><div>cũ</div>").unwrap();
    let div = doc.find("div").unwrap();
    let text = doc.children(div).next().unwrap();
    let mut current = build(&doc, 400.).unwrap();
    assert!(doc.set_text(text, "tên mới"));
    assert!(doc.set_attr(div, "class", "red"));
    let expected = build(&doc, 400.).unwrap();
    let old = current.commands[1].rect;
    let damage = current.update(expected.clone());
    assert_eq!(current, expected);
    assert_eq!(damage.rows, vec![1]);
    assert!(damage.regions.contains(&old));
    let next = build(&doc, 270.).unwrap();
    assert!(!current.update(next.clone()).regions.is_empty());
    assert_eq!(current, next);
    assert!(current.update(next).regions.is_empty());
    assert!(doc.detach(div));
    let removed = build(&doc, 270.).unwrap();
    assert!(!current.update(removed.clone()).regions.is_empty());
    assert_eq!(current, removed);
}
