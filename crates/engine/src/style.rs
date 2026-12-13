//! Bounded author cascade for the first block/flex/grid fixtures.
use crate::dom::{Document, Handle, Kind};
use cssparser::{Delimiter, Parser, ToCss, Token};
use selectors::parser::{self, Combinator, Component, ParseRelative, SelectorList};
use std::{
    collections::HashMap,
    fmt,
    hash::{Hash, Hasher},
};

#[derive(Clone, Debug, Eq, PartialEq, Default)]
struct Atom(String);
impl From<&str> for Atom {
    fn from(s: &str) -> Self {
        Self(s.to_owned())
    }
}
impl precomputed_hash::PrecomputedHash for Atom {
    fn precomputed_hash(&self) -> u32 {
        let mut h = std::hash::DefaultHasher::new();
        self.0.hash(&mut h);
        h.finish() as u32
    }
}
impl ToCss for Atom {
    fn to_css<W: fmt::Write>(&self, d: &mut W) -> fmt::Result {
        cssparser::serialize_identifier(&self.0, d)
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
enum Unsupported {}
impl ToCss for Unsupported {
    fn to_css<W: fmt::Write>(&self, _: &mut W) -> fmt::Result {
        match *self {}
    }
}
impl parser::PseudoElement for Unsupported {}
impl parser::NonTSPseudoClass for Unsupported {
    fn is_active_or_hover(&self) -> bool {
        match *self {}
    }
    fn is_user_action_state(&self) -> bool {
        match *self {}
    }
}
#[derive(Clone, Debug)]
struct Css;
impl selectors::SelectorImpl for Css {
    type ExtraMatchingData<'a> = ();
    type AttrValue = Atom;
    type Identifier = Atom;
    type LocalName = Atom;
    type NamespaceUrl = Atom;
    type NamespacePrefix = Atom;
    type BorrowedLocalName = Atom;
    type BorrowedNamespaceUrl = Atom;
    type NonTSPseudoClass = Unsupported;
    type PseudoElement = Unsupported;
}
impl<'i> selectors::Parser<'i> for Css {
    type Impl = Css;
    type Error = parser::SelectorParseErrorKind;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Display {
    None,
    Block,
    Flex,
    Grid,
    Inline,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub color: u32,
    pub background: Option<u32>,
    pub size: f32,
    pub display: Display,
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub padding: f32,
    pub margin: f32,
    pub border: f32,
}
impl Default for Style {
    fn default() -> Self {
        Self {
            color: 0x202020,
            background: None,
            size: 16.,
            display: Display::Inline,
            width: None,
            height: None,
            padding: 0.,
            margin: 0.,
            border: 0.,
        }
    }
}

#[derive(Clone, Copy)]
enum Value {
    Color(u32),
    Background(u32),
    Size(f32),
    Display(Display),
    Width(f32),
    Height(f32),
    Padding(f32),
    Margin(f32),
    Border(f32),
}
impl Value {
    fn apply(self, s: &mut Style) {
        match self {
            Self::Color(v) => s.color = v,
            Self::Background(v) => s.background = Some(v),
            Self::Size(v) => s.size = v,
            Self::Display(v) => s.display = v,
            Self::Width(v) => s.width = Some(v),
            Self::Height(v) => s.height = Some(v),
            Self::Padding(v) => s.padding = v,
            Self::Margin(v) => s.margin = v,
            Self::Border(v) => s.border = v,
        }
    }
}
fn color(token: &Token) -> Option<u32> {
    match token {
        Token::Hash(s) | Token::IDHash(s)
            if s.is_ascii() && s.bytes().all(|b| b.is_ascii_hexdigit()) =>
        {
            let n = u32::from_str_radix(s, 16).ok()?;
            match s.len() {
                3 => Some((((n & 0xf00) << 8) | ((n & 0xf0) << 4) | (n & 15)) * 17),
                6 => Some(n),
                _ => None,
            }
        }
        _ => None,
    }
}
fn value(name: &str, t: &Token) -> Option<Value> {
    match name {
        "color" => Some(Value::Color(color(t)?)),
        "background" | "background-color" => Some(Value::Background(color(t)?)),
        "display" => {
            let Token::Ident(s) = t else { return None };
            Some(Value::Display(match s.to_ascii_lowercase().as_str() {
                "block" => Display::Block,
                "flex" => Display::Flex,
                "grid" => Display::Grid,
                "inline" => Display::Inline,
                "none" => Display::None,
                _ => return None,
            }))
        }
        _ => {
            let n = match t {
                Token::Dimension { value, unit, .. } if unit.eq_ignore_ascii_case("px") => *value,
                Token::Number { value: 0., .. } => 0.,
                _ => return None,
            };
            if !(0. ..=16384.).contains(&n) {
                return None;
            }
            Some(match name {
                "font-size" if n <= 512. => Value::Size(n),
                "width" => Value::Width(n),
                "height" => Value::Height(n),
                "padding" => Value::Padding(n),
                "margin" => Value::Margin(n),
                "border-width" if n <= 64. => Value::Border(n),
                _ => return None,
            })
        }
    }
}
type Declarations = Vec<(bool, Value)>;
fn declarations(p: &mut Parser) -> Declarations {
    let mut out = vec![];
    while !p.is_exhausted() {
        let decl: Result<_, cssparser::ParseError<()>> =
            p.parse_until_after(Delimiter::Semicolon, |input| {
                let name = input.expect_ident()?.to_ascii_lowercase();
                input.expect_colon()?;
                let val = value(&name, input.next()?)
                    .ok_or_else(|| input.new_error_for_next_token::<()>())?;
                let important = input.try_parse(cssparser::parse_important).is_ok();
                input.expect_exhausted()?;
                Ok((important, val))
            });
        if let Ok(d) = decl {
            out.push(d);
        }
    }
    out
}
struct Rule {
    selectors: SelectorList<Css>,
    values: Declarations,
}
fn rules(text: &str, out: &mut Vec<Rule>) {
    let mut p = Parser::new(text);
    while !p.is_exhausted() {
        let selectors = p.parse_until_before(Delimiter::CurlyBracketBlock, |p| {
            SelectorList::parse(&Css, p, ParseRelative::No)
        });
        if p.expect_curly_bracket_block().is_err() {
            break;
        }
        let values: Result<_, cssparser::ParseError<()>> =
            p.parse_nested_block(|p| Ok(declarations(p)));
        if let (Ok(selectors), Ok(values)) = (selectors, values) {
            if !values.is_empty(){out.push(Rule { selectors, values });}
        }
    }
}
fn matches(d: &Document, h: Handle, s: &parser::Selector<Css>) -> bool {
    let mut current = h;
    for c in s.iter_raw_match_order() {
        let yes = match c {
            Component::LocalName(n) => d.name(current).is_some_and(|q| *q.local == n.lower_name.0),
            Component::ID(id) => d.attr(current, "id") == Some(&id.0),
            Component::Class(class) => d
                .attr(current, "class")
                .is_some_and(|s| s.split_ascii_whitespace().any(|v| v == class.0)),
            Component::ExplicitUniversalType => d.name(current).is_some(),
            Component::Combinator(Combinator::Child) => {
                let Some(p) = d.parent(current) else {
                    return false;
                };
                current = p;
                true
            }
            _ => false,
        };
        if !yes {
            return false;
        }
    }
    true
}

pub fn compute(d: &Document) -> Option<HashMap<Handle, Style>> {
    Some(cascade(d)?.styles)
}

#[derive(Default)]
pub(crate) struct Cascade {
    pub styles: HashMap<Handle, Style>,
    pub children: HashMap<Handle, Vec<Handle>>,
    pub parent: HashMap<Handle, Handle>,
}
impl Cascade {
    pub fn children(&self, h: Handle) -> impl Iterator<Item = Handle> + '_ {
        self.children.get(&h).into_iter().flatten().copied()
    }
    pub fn parent(&self, h: Handle) -> Option<Handle> {
        self.parent.get(&h).copied()
    }
}
pub(crate) fn cascade(d: &Document) -> Option<Cascade> {
    let mut result = Cascade::default();
    let mut sheets = HashMap::new();
    let mut scopes = HashMap::new();
    let mut slots = HashMap::new();
    let mut stack = vec![(d.root(), d.root())];
    while let Some((h, scope)) = stack.pop() {
        scopes.insert(h, scope);
        if d.host(scope).is_some() && d.name(h).is_some_and(|n| &*n.local == "slot") {
            slots
                .entry((scope, d.attr(h, "name").unwrap_or("")))
                .or_insert(h);
        }
        if let Some(root) = d.shadow(h) {
            stack.push((root, root));
        }
        if let Some(css) = d.sheet(h) {
            rules(css, sheets.entry(scope).or_default());
        } else if d.name(h).is_some_and(|n| &*n.local == "style") {
            let text = d.children(h).filter_map(|i| d.text(i)).collect::<String>();
            rules(&text, sheets.entry(scope).or_default());
        }
        let children = d.children(h).collect::<Vec<_>>();
        stack.extend(children.into_iter().rev().map(|kid| (kid, scope)));
    }
    // Only the first matching slot receives a host's direct slottable children.
    for (&h, &scope) in &scopes {
        if let Some(host) = d.host(h) {
            for child in d
                .children(host)
                .filter(|&c| matches!(d.kind(c), Some(Kind::Element | Kind::Text)))
            {
                if let Some(&slot) = slots.get(&(scope, d.attr(child, "slot").unwrap_or(""))) {
                    result.children.entry(slot).or_default().push(child);
                }
            }
        }
    }
    let mut stack = vec![d.root()];
    let mut order = vec![];
    while let Some(h) = stack.pop() {
        order.push(h);
        let kids = result
            .children
            .entry(h)
            .or_insert_with(|| d.children(d.shadow(h).unwrap_or(h)).collect());
        for &kid in kids.iter().rev() {
            result.parent.insert(kid, h);
            stack.push(kid);
        }
    }
    let mut styles = HashMap::<Handle, Style>::new();
    let mut budget = 1_000_000usize;
    for h in order {
        let inherited = result
            .parent(h)
            .and_then(|p| styles.get(&p))
            .copied()
            .unwrap_or_default();
        let mut style = Style {
            color: inherited.color,
            size: inherited.size,
            ..Default::default()
        };
        if let Some(q) = d.name(h) {
            match &*q.local {
                "html" | "body" | "main" | "article" | "section" | "div" | "p" => {
                    style.display = Display::Block
                }
                "a" if d.attr(h,"href").is_some()=>style.color=0x075fa8,
                "button" => {
                    style.background=Some(0xeaf0ed);
                    style.padding=6.;
                    style.border=1.;
                }
                "h2"|"h3"|"h4" => {
                    style.display=Display::Block;
                    style.size=(style.size * if &*q.local=="h2" {1.5} else {1.2}).min(512.);
                }
                "h1" => {
                    style.display = Display::Block;
                    style.size = (style.size * 2.).min(512.);
                }
                "head" | "script" | "style" | "template" => style.display = Display::None,
                _ => {}
            }
            let mut candidates = vec![];
            for rule in sheets.get(&scopes[&h]).into_iter().flatten() {
                // Stop matching expensive author rules without discarding the page.
                if rule.selectors.len()>budget {budget=0;break;}
                budget-=rule.selectors.len();
                if let Some(spec) = rule
                    .selectors
                    .slice()
                    .iter()
                    .filter(|s| matches(d, h, s))
                    .map(|s| s.specificity())
                    .max()
                {
                    candidates.extend(
                        rule.values
                            .iter()
                            .map(|&(important, v)| ((important, spec), v)),
                    );
                }
            }
            if let Some(inline) = d.attr(h, "style") {
                candidates.extend(
                    declarations(&mut Parser::new(inline))
                        .into_iter()
                        .map(|(imp, v)| ((imp, u32::MAX), v)),
                );
            }
            candidates.sort_by_key(|(priority, _)| *priority);
            for (_, v) in candidates {
                v.apply(&mut style);
            }
        } else if !matches!(d.kind(h), Some(Kind::Text | Kind::Document)) {
            style.display = Display::None;
        }
        if d.attr(h,"hidden").is_some() || (scopes[&h] == d.root() && d.hidden(h)) {
            style.display = Display::None;
        }
        styles.insert(h, style);
    }
    result.styles = styles;
    Some(result)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cascade() {
        let d=crate::parse("<style>p {color:#123;font-size:24px} .story {color:#456} #lead {color:#abcdef !important} #lead {font-size:bogus} </style><p class=story id=lead style='color:#000'>Văn <b>bản</b></p>").unwrap();
        let styles = compute(&d).unwrap();
        let p = styles[&d.find("p").unwrap()];
        assert_eq!(p.color, 0xabcdef);
        assert_eq!(p.size, 24.);
        assert_eq!(styles[&d.find("b").unwrap()].color, p.color);
    }
    #[test]
    fn source_order_and_child() {
        let d=crate::parse("<style>p, b {width:5px} section > p {width:50px} section > p {width:60px} p{height:-3px}</style><section><p>x<b>y</b>").unwrap();
        let styles = compute(&d).unwrap();
        let p = styles[&d.find("p").unwrap()];
        assert_eq!(p.width, Some(60.));
        assert_eq!(p.height, None);
        assert_eq!(styles[&d.find("b").unwrap()].width, Some(5.));
    }
}
