//! Bounded layout pass. Coordinates are logical CSS pixels in document space.
use crate::{
    dom::{Document, Handle, Kind},
    style::{self, Display, Style},
};
use parley::{FontContext, Layout, LayoutContext, StyleProperty};
use std::collections::HashMap;
use taffy::prelude::{AvailableSpace, Dimension, NodeId, Size, TaffyTree};

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}
#[derive(Debug)]
pub struct BoxNode {
    pub handle: Handle,
    pub rect: Rect,
    pub style: Style,
    pub text: String,
}

fn taffy_style(s: Style) -> taffy::Style {
    let dim = |v: Option<f32>| v.map(Dimension::length).unwrap_or(Dimension::auto());
    taffy::Style {
        display: match s.display {
            Display::Flex => taffy::Display::Flex,
            Display::Grid => taffy::Display::Grid,
            Display::None => taffy::Display::None,
            _ => taffy::Display::Block,
        },
        size: Size {
            width: dim(s.width),
            height: dim(s.height),
        },
        padding: taffy::Rect::length(s.padding),
        margin: taffy::Rect::length(s.margin),
        border: taffy::Rect::length(s.border),
        ..Default::default()
    }
}

pub fn layout(d: &Document, width: f32) -> Option<Vec<BoxNode>> {
    if !(1. ..=16384.).contains(&width) {
        return None;
    }
    let cascade = style::cascade(d)?;
    let styles = &cascade.styles;
    let mut tree = TaffyTree::<Layout<()>>::new();
    let mut fonts = FontContext::new();
    let mut cx = LayoutContext::<()>::new();
    let mut order = Vec::new();
    let mut stack = vec![(d.root(), 0)];
    while let Some((h, depth)) = stack.pop() {
        // Oversized pages degrade to their top part instead of failing outright.
        if depth > 128 {
            continue;
        }
        if order.len() >= 8192 {
            break;
        }
        if styles[&h].display == Display::None {
            continue;
        }
        if matches!(d.kind(h), Some(Kind::Text)) && d.text(h)?.trim().is_empty() {
            continue;
        }
        order.push(h);
        let children = cascade.children(h).collect::<Vec<_>>();
        stack.extend(children.into_iter().rev().map(|kid| (kid, depth + 1)));
    }
    let mut ids = HashMap::<Handle, NodeId>::new();
    let mut texts = HashMap::new();
    for &h in order.iter().rev() {
        let mut s = styles[&h];
        if h == d.root() {
            s.width = Some(width);
        }
        let label = match d.name(h).map(|n|n.local.as_ref()) {
            Some("img")=>d.attr(h,"alt"),
            Some("button"|"a") if d.children(h).all(|c| d.text(c).is_none_or(|s|s.trim().is_empty()) && d.name(c).is_none_or(|n|matches!(&*n.local,"svg"|"i")))=>d.attr(h,"aria-label").or_else(||d.attr(h,"title")),
            _=>None,
        }.filter(|t|!t.trim().is_empty());
        let node = if matches!(d.kind(h), Some(Kind::Text)) || label.is_some() {
            let text = label.unwrap_or(d.text(h)?).split_whitespace().collect::<Vec<_>>().join(" ");
            let mut builder = cx.ranged_builder(&mut fonts, &text, 1., true);
            builder.push_default(StyleProperty::FontSize(s.size));
            builder.push_default(StyleProperty::LineHeight(
                parley::LineHeight::FontSizeRelative(1.5),
            ));
            let lines = builder.build(&text);
            texts.insert(h, text);
            tree.new_leaf_with_context(taffy_style(s), lines).ok()?
        } else {
            let kids = cascade
                .children(h)
                .filter_map(|k| ids.get(&k).copied())
                .collect::<Vec<_>>();
            let mut style=taffy_style(s);
            // Allow horizontal menus to wrap instead of squeezing each word to a few pixels.
            if s.display==Display::Flex || (s.display!=Display::Grid && d.name(h).is_some_and(|n| &*n.local=="nav")) {
                style.display=taffy::Display::Flex;
                style.flex_wrap=taffy::FlexWrap::Wrap;
            }
            tree.new_with_children(style, &kids).ok()?
        };
        ids.insert(h, node);
    }
    tree.compute_layout_with_measure(
        ids[&d.root()],
        Size {
            width: AvailableSpace::Definite(width),
            height: AvailableSpace::MaxContent,
        },
        |input, _, text, s| {
            taffy::compute_leaf_layout(
                input,
                s,
                |_, _| 0.,
                |known, available| {
                    let Some(lines) = text else {
                        return Size::ZERO;
                    };
                    let wrap = known.width.or(match available.width {
                        AvailableSpace::Definite(w) => Some(w),
                        AvailableSpace::MinContent => Some(0.),
                        AvailableSpace::MaxContent => None,
                    });
                    lines.break_all_lines(wrap);
                    Size {
                        width: known.width.unwrap_or(lines.width()),
                        height: known.height.unwrap_or(lines.height()),
                    }
                },
            )
        },
    )
    .ok()?;
    let mut coords = HashMap::<Handle, Rect>::new();
    let mut boxes = Vec::new();
    for handle in order {
        let l = tree.layout(ids[&handle]).ok()?;
        let parent = cascade
            .parent(handle)
            .and_then(|p| coords.get(&p))
            .copied()
            .unwrap_or_default();
        let rect = Rect {
            x: parent.x + l.location.x,
            y: parent.y + l.location.y,
            width: l.size.width,
            height: l.size.height,
        };
        if [rect.x, rect.y, rect.width, rect.height]
            .iter()
            .any(|v| !v.is_finite() || v.abs() > 1_000_000.)
        {
            return None;
        }
        coords.insert(handle, rect);
        boxes.push(BoxNode {
            handle,
            rect,
            style: styles[&handle],
            text: texts.remove(&handle).unwrap_or_default(),
        });
    }
    Some(boxes)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn block_flex_grid_and_resize() {
        let d=crate::parse("<div style='display:flex'><section style='width:40px;height:20px'></section><main style='width:60px'></main></div><aside style='display:none'>ẩn</aside><article style='display:grid'><p style='height:30px'></p></article>").unwrap();
        let run = |w| layout(&d, w).unwrap();
        let first = run(320.);
        let get = |name: &str| {
            first
                .iter()
                .find(|v| v.handle == d.find(name).unwrap())
                .unwrap()
                .rect
        };
        assert_eq!(get("main").x, 40.);
        assert_eq!(get("article").y, 20.);
        assert_eq!(get("article").height, 30.);
        assert!(!first.iter().any(|v| v.handle == d.find("aside").unwrap()));
        assert_eq!(get("div").width, 320.);
        assert_eq!(run(480.)[0].rect.width, 480.);
        assert!(layout(&d, f32::NAN).is_none());
    }
    #[test]
    fn vietnamese_wrap() {
        let d = crate::parse(&format!("<p>{}", "Bến đò buổi sớm ".repeat(20))).unwrap();
        let height = |w| layout(&d, w).unwrap()[0].rect.height;
        assert!(height(160.) > height(480.));
    }
}

#[test]
fn slot_distribution_and_scopes() {
    let mut d = crate::parse(
        "<style>span{width:31px}</style><div><span slot='a'>light</span>default</div>",
    )
    .unwrap();
    let h = d.find("div").unwrap();
    let light = d.find("span").unwrap();
    let root = d.attach_shadow(h).unwrap();
    for (tag, value) in [
        ("style", "span{width:52px}"),
        ("span", "inner"),
        ("slot", "fallback"),
        ("slot", "empty"),
    ] {
        let el = d.create_element(tag);
        if value == "fallback" {
            d.set_attr(el, "name", "a");
        }
        let text = d.create_text(value);
        assert!(d.append(root, el) && d.append(el, text));
    }
    let boxes = layout(&d, 320.).unwrap();
    assert_eq!(
        boxes
            .iter()
            .filter(|b| !b.text.is_empty())
            .map(|b| b.text.as_str())
            .collect::<Vec<_>>(),
        ["inner", "light", "default"]
    );
    assert_eq!(
        boxes
            .iter()
            .find(|b| b.handle == light)
            .unwrap()
            .style
            .width,
        Some(31.)
    );
    assert!(boxes.iter().any(|b| b.style.width == Some(52.)));
    d.set_attr(light, "slot", "missing");
    let boxes = layout(&d, 320.).unwrap();
    assert!(boxes.iter().any(|b| b.text == "fallback"));
    assert!(!boxes.iter().any(|b| b.text == "light"));
    assert_eq!(d.parent(light), Some(h));
}

#[test]
fn cosmetic_changes() {
    let mut doc = crate::parse("<p style='display:block!important'>kept").unwrap();
    let p = doc.find("p").unwrap();
    let visible = |d: &crate::dom::Document| layout(d, 320.).unwrap().iter().any(|b| b.handle == p);
    doc.set_cosmetics(".ad\n#other");
    assert!(visible(&doc));
    doc.set_attr(p, "class", "extra ad");
    assert!(!visible(&doc));
    doc.set_cosmetics("");
    assert!(visible(&doc));
}
