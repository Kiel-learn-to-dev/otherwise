//! Detaching changes tree membership only. Only the owner may reclaim an
//! unreferenced leaf, after checking any external roots (e.g. script handles).
use html5ever::{QualName, ns};
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Handle {
    document: u64,
    index: usize,
    generation: u64,
}

#[derive(Default)]
pub enum Kind {
    #[default]
    Text,
    Document,
    Fragment,
    Element,
    Comment,
    Processing(String),
    Doctype(Box<(String, String, String)>),
}
#[derive(Default)]
pub(crate) struct Node {
    pub kind: Kind,
    pub name: Option<QualName>,
    pub text: String,
    pub attrs: Vec<html5ever::Attribute>,
    pub(crate) shadow: Option<usize>,
    pub(crate) host: Option<usize>,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    pub template: Option<usize>,
    pub generation: u64,
    pub vacant: bool,
}

pub struct Document {
    id: u64,
    pub(crate) nodes: Vec<Node>,
    free: Vec<usize>,
    cosmetics: std::collections::HashSet<String>,
    sheets: std::collections::HashMap<Handle, String>,
    pub quirks: html5ever::tree_builder::QuirksMode,
}
impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}
impl Document {
    pub fn new() -> Self {
        Self::from_nodes(vec![Node {
            kind: Kind::Document,
            ..Default::default()
        }])
    }
    pub(crate) fn from_nodes(nodes: Vec<Node>) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let id = NEXT
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .expect("document identity exhausted");
        Self {
            id,
            nodes,
            quirks: html5ever::tree_builder::QuirksMode::NoQuirks,
            free: vec![],
            cosmetics: Default::default(),
            sheets: Default::default(),
        }
    }
    fn handle(&self, index: usize) -> Handle {
        Handle {
            document: self.id,
            index,
            generation: self.nodes[index].generation,
        }
    }
    pub(crate) fn node(&self, h: Handle) -> Option<&Node> {
        let node = self.nodes.get(h.index)?;
        (h.document == self.id && !node.vacant && h.generation == node.generation).then_some(node)
    }
    pub fn kind(&self, h: Handle) -> Option<&Kind> {
        Some(&self.node(h)?.kind)
    }
    pub fn attr(&self, h: Handle, key: &str) -> Option<&str> {
        self.node(h)?
            .attrs
            .iter()
            .find(|a| a.name.ns == ns!() && &*a.name.local == key)
            .map(|a| &*a.value)
    }
    pub fn template(&self, h: Handle) -> Option<Handle> {
        Some(self.handle(self.node(h)?.template?))
    }
    pub fn find(&self, tag: &str) -> Option<Handle> {
        let mut stack = vec![self.root()];
        while let Some(h) = stack.pop() {
            if self.name(h).is_some_and(|name| &*name.local == tag) {
                return Some(h);
            }
            stack.extend(
                self.nodes[h.index]
                    .children
                    .iter()
                    .rev()
                    .map(|&i| self.handle(i)),
            );
        }
        None
    }
    pub fn set_cosmetics(&mut self, rules: &str) {
        self.cosmetics = rules.lines().map(String::from).collect();
    }
    pub(crate) fn hidden(&self, h: Handle) -> bool {
        !self.cosmetics.is_empty()
            && (self
                .attr(h, "id")
                .is_some_and(|id| self.cosmetics.contains(&format!("#{id}")))
                || self.attr(h, "class").is_some_and(|classes| {
                    classes
                        .split_ascii_whitespace()
                        .any(|c| self.cosmetics.contains(&format!(".{c}")))
                }))
    }
    pub fn set_sheet(&mut self, node: Handle, css: String) {
        self.sheets.insert(node, css);
    }
    pub(crate) fn sheet(&self, node: Handle) -> Option<&str> {
        self.sheets.get(&node).map(String::as_str)
    }
    pub fn article(&self) -> crate::Article {
        crate::tree::project(&self.nodes)
    }
    pub fn root(&self) -> Handle {
        self.handle(0)
    }
    pub fn attach_shadow(&mut self, h: Handle) -> Option<Handle> {
        let name = &*self.name(h)?.local;
        if self.node(h)?.shadow.is_some()
            || !(name.contains('-')
                || matches!(
                    name,
                    "article"
                        | "aside"
                        | "blockquote"
                        | "body"
                        | "div"
                        | "footer"
                        | "h1"
                        | "h2"
                        | "h3"
                        | "h4"
                        | "h5"
                        | "h6"
                        | "header"
                        | "main"
                        | "nav"
                        | "p"
                        | "section"
                        | "span"
                ))
        {
            return None;
        }
        let root = self.alloc(Node {
            kind: Kind::Fragment,
            host: Some(h.index),
            ..Default::default()
        });
        self.nodes[h.index].shadow = Some(root.index);
        Some(root)
    }
    pub fn shadow(&self, h: Handle) -> Option<Handle> {
        Some(self.handle(self.node(h)?.shadow?))
    }
    pub fn host(&self, h: Handle) -> Option<Handle> {
        Some(self.handle(self.node(h)?.host?))
    }
    pub fn release_shadow(&mut self, h: Handle) {
        if let Some(root) = self.shadow(h) {
            self.nodes[root.index].host = None;
            self.nodes[h.index].shadow = None;
        }
    }
    /// Find the nearest native control for a painted descendant, including nested labels.
    pub fn control(&self, mut h:Handle)->Option<Handle>{
        loop {
            match self.name(h).map(|n|n.local.as_ref()) {
                Some("a") if self.attr(h,"href").is_some()=>return Some(h),
                Some("button")=>return self.attr(h,"disabled").is_none().then_some(h),
                Some(_) if self.attr(h,"role")==Some("button")=>return Some(h),
                _=>h=self.parent(h)?,
            }
        }
    }
    pub fn parent(&self, h: Handle) -> Option<Handle> {
        Some(self.handle(self.node(h)?.parent?))
    }
    pub fn children(&self, h: Handle) -> impl Iterator<Item = Handle> + '_ {
        self.node(h)
            .into_iter()
            .flat_map(|node| node.children.iter())
            .map(|&i| self.handle(i))
    }
    pub fn text(&self, h: Handle) -> Option<&str> {
        Some(&self.node(h)?.text)
    }
    pub fn name(&self, h: Handle) -> Option<&QualName> {
        self.node(h)?.name.as_ref()
    }
    fn alloc(&mut self, mut node: Node) -> Handle {
        let index = if let Some(index) = self.free.pop() {
            node.generation = self.nodes[index].generation;
            self.nodes[index] = node;
            index
        } else {
            self.nodes.push(node);
            self.nodes.len() - 1
        };
        self.handle(index)
    }
    pub fn create_text(&mut self, value: &str) -> Handle {
        self.alloc(Node {
            text: value.into(),
            ..Default::default()
        })
    }
    pub fn create_element(&mut self, name: &str) -> Handle {
        self.alloc(Node {
            kind: Kind::Element,
            name: Some(QualName::new(None, ns!(html), name.into())),
            ..Default::default()
        })
    }
    pub fn set_text(&mut self, h: Handle, value: &str) -> bool {
        if !matches!(self.kind(h), Some(Kind::Text)) || value.len() > 65536 {
            return false;
        }
        self.nodes[h.index].text = value.to_owned();
        true
    }
    pub fn remove_attr(&mut self, h: Handle, key: &str) -> bool {
        if self.name(h).is_none() {
            return false;
        }
        self.nodes[h.index]
            .attrs
            .retain(|a| a.name.ns != ns!() || &*a.name.local != key);
        true
    }
    pub fn set_attr(&mut self, h: Handle, key: &str, value: &str) -> bool {
        if self.name(h).is_none() || key.is_empty() || key.len() > 256 || value.len() > 65536 {
            return false;
        }
        let attrs = &mut self.nodes[h.index].attrs;
        if let Some(a) = attrs
            .iter_mut()
            .find(|a| a.name.ns == ns!() && &*a.name.local == key)
        {
            a.value = value.into();
        } else {
            attrs.push(html5ever::Attribute {
                name: QualName::new(None, ns!(), key.into()),
                value: value.into(),
            });
        }
        true
    }
    pub fn detach(&mut self, h: Handle) -> bool {
        if h.index == 0 || self.node(h).is_none() {
            return false;
        }
        if let Some(p) = self.nodes[h.index].parent.take() {
            self.nodes[p].children.retain(|&i| i != h.index);
        }
        true
    }
    pub fn append(&mut self, parent: Handle, child: Handle) -> bool {
        if self.node(parent).is_none()
            || self.node(child).is_none()
            || child.index == 0
            || matches!(self.kind(child), Some(Kind::Fragment))
            || (parent.index != 0 && self.name(parent).is_none() && self.host(parent).is_none())
        {
            return false;
        }
        let mut ancestor = Some(parent);
        while let Some(a) = ancestor {
            if a == child {
                return false;
            }
            ancestor = self.parent(a).or_else(|| self.host(a));
        }
        self.detach(child);
        self.nodes[child.index].parent = Some(parent.index);
        self.nodes[parent.index].children.push(child.index);
        true
    }
    pub fn release_leaf(&mut self, h: Handle) -> bool {
        let Some(node) = self.node(h) else {
            return false;
        };
        if h.index == 0
            || node.parent.is_some()
            || node.host.is_some()
            || node.shadow.is_some()
            || !node.children.is_empty()
            || node.template.is_some()
            || self.nodes.iter().any(|n| n.template == Some(h.index))
        {
            return false;
        }
        let generation = node.generation.checked_add(1);
        self.nodes[h.index] = Node {
            generation: generation.unwrap_or(u64::MAX),
            vacant: true,
            ..Default::default()
        };
        if generation.is_some() {
            self.free.push(h.index);
        }
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detach_keeps_identity_but_release_invalidates_it() {
        let mut doc = Document::new();
        let text = doc.create_text("Hà Nội");
        assert!(doc.append(doc.root(), text));
        assert!(!doc.release_leaf(text));
        assert!(doc.detach(text));
        assert_eq!(doc.text(text), Some("Hà Nội"));
        assert!(doc.append(doc.root(), text));
        assert!(doc.detach(text));
        assert!(doc.release_leaf(text));
        let new = doc.create_text("Huế");
        assert_eq!(new.index, text.index);
        assert_ne!(new, text);
        assert_eq!(doc.text(text), None);
        assert!(!doc.append(doc.root(), text));
    }
    #[test]
    fn rejects_foreign_handles_and_cycles() {
        let mut a = Document::new();
        let b = Document::new();
        let one = a.create_element("div");
        let two = a.create_element("span");
        assert!(a.append(a.root(), one));
        assert!(a.append(one, two));
        assert!(!a.append(two, one));
        assert!(!a.append(one, b.root()));
        assert!(!a.append(two, a.root()));
        assert_eq!(a.parent(one), Some(a.root()));
    }
}
