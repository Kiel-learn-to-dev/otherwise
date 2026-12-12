use crate::Article;
use html5ever::{
    Attribute, QualName,
    tendril::StrTendril,
    tree_builder::{ElementFlags, NodeOrText, QuirksMode, TreeSink},
};
use std::{
    borrow::Cow,
    cell::{Ref, RefCell},
};

// Append-only for one parse. Numeric IDs never cross the parser boundary or get recycled.
type Id = usize;
#[derive(Default)]
struct Node {
    name: Option<QualName>,
    text: String,
    href: Option<String>,
    parent: Option<Id>,
    children: Vec<Id>,
    template: Option<Id>,
}
pub(super) struct Sink(RefCell<Vec<Node>>);
impl Default for Sink {
    fn default() -> Self {
        Self(RefCell::new(vec![Node::default()]))
    }
}
impl Sink {
    fn push(&self, node: Node) -> Id {
        let mut arena = self.0.borrow_mut();
        let id = arena.len();
        arena.push(node);
        id
    }
    fn insert(&self, parent: Id, child: NodeOrText<Id>, before: Option<Id>) {
        let id = match child {
            NodeOrText::AppendNode(i) => {
                self.remove_from_parent(&i);
                i
            }
            NodeOrText::AppendText(text) => self.push(Node {
                text: text.to_string(),
                ..Default::default()
            }),
        };
        let mut arena = self.0.borrow_mut();
        arena[id].parent = Some(parent);
        let list = &mut arena[parent].children;
        let at = before
            .and_then(|s| list.iter().position(|&id| id == s))
            .unwrap_or(list.len());
        list.insert(at, id);
    }
}

fn project(nodes: &[Node]) -> Article {
    let mut result = Article::default();
    let mut stack = vec![(0, None)];
    while let Some((id, mut block)) = stack.pop() {
        let n = &nodes[id];
        let tag = n.name.as_ref().map_or("", |q| q.local.as_ref());
        match tag {
            "head" | "script" | "style" | "template" => continue,
            "h1" if result.heading.is_empty() => block = Some(true),
            "a" if result.links.len() < 64 => {
                if let Some(href) = &n.href {
                    result.links.push(href.clone());
                }
            }
            "p" => {
                result.paragraphs.push(String::new());
                block = Some(false);
            }
            _ => {}
        }
        if let Some(heading) = block {
            let out = if heading {
                Some(&mut result.heading)
            } else {
                result.paragraphs.last_mut()
            };
            if let Some(out) = out {
                out.push_str(&n.text);
                if tag == "br" {
                    out.push(' ');
                }
            }
        }
        stack.extend(n.children.iter().rev().map(|&i| (i, block)));
    }
    let normalize = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    result.heading = normalize(&result.heading);
    result.paragraphs = result
        .paragraphs
        .iter()
        .map(|s| normalize(s))
        .filter(|s| !s.is_empty())
        .collect();
    result
}

impl TreeSink for Sink {
    type Handle = Id;
    type Output = Article;
    type ElemName<'a> = Ref<'a, QualName>;
    fn finish(self) -> Article {
        project(&self.0.into_inner())
    }
    fn parse_error(&self, _: Cow<'static, str>) {}
    fn get_document(&self) -> Id {
        0
    }
    fn elem_name(&self, id: &Id) -> Ref<'_, QualName> {
        Ref::map(self.0.borrow(), |a| {
            a[*id].name.as_ref().expect("TreeSink element handle")
        })
    }
    fn create_element(&self, name: QualName, attrs: Vec<Attribute>, flags: ElementFlags) -> Id {
        let template = flags.template.then(|| self.push(Node::default()));
        self.push(Node {
            name: Some(name),
            href: attrs
                .into_iter()
                .find(|a| a.name.local == html5ever::local_name!("href") && a.value.len() <= 2048)
                .map(|a| a.value.to_string()),
            template,
            ..Default::default()
        })
    }
    fn create_comment(&self, _: StrTendril) -> Id {
        self.push(Node::default())
    }
    fn create_pi(&self, _: StrTendril, _: StrTendril) -> Id {
        self.push(Node::default())
    }
    fn append(&self, parent: &Id, child: NodeOrText<Id>) {
        self.insert(*parent, child, None)
    }
    fn append_based_on_parent_node(&self, e: &Id, prev: &Id, child: NodeOrText<Id>) {
        let parent = self.0.borrow()[*e].parent;
        if parent.is_some() {
            self.append_before_sibling(e, child)
        } else {
            self.append(prev, child)
        }
    }
    fn append_doctype_to_document(&self, _: StrTendril, _: StrTendril, _: StrTendril) {}
    fn get_template_contents(&self, id: &Id) -> Id {
        self.0.borrow()[*id]
            .template
            .expect("TreeSink template handle")
    }
    fn same_node(&self, x: &Id, y: &Id) -> bool {
        x == y
    }
    fn set_quirks_mode(&self, _: QuirksMode) {}
    fn append_before_sibling(&self, s: &Id, child: NodeOrText<Id>) {
        let parent = self.0.borrow()[*s].parent;
        if let Some(p) = parent {
            self.insert(p, child, Some(*s))
        }
    }
    fn add_attrs_if_missing(&self, _: &Id, _: Vec<Attribute>) {}
    fn remove_from_parent(&self, id: &Id) {
        let mut a = self.0.borrow_mut();
        if let Some(p) = a[*id].parent.take() {
            a[p].children.retain(|i| i != id);
        }
    }
    fn reparent_children(&self, from: &Id, to: &Id) {
        let mut a = self.0.borrow_mut();
        let children = std::mem::take(&mut a[*from].children);
        for &c in &children {
            a[c].parent = Some(*to);
        }
        a[*to].children.extend(children);
    }
}
