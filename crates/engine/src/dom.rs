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
pub(crate) struct Node {
    pub name: Option<QualName>,
    pub text: String,
    pub href: Option<String>,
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
}
impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}
impl Document {
    pub fn new() -> Self {
        Self::from_nodes(vec![Node::default()])
    }
    pub(crate) fn from_nodes(nodes: Vec<Node>) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let id = NEXT
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .expect("document identity exhausted");
        Self {
            id,
            nodes,
            free: vec![],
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
    pub fn root(&self) -> Handle {
        self.handle(0)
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
            name: Some(QualName::new(None, ns!(html), name.into())),
            ..Default::default()
        })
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
            || (parent.index != 0 && self.name(parent).is_none())
        {
            return false;
        }
        let mut ancestor = Some(parent);
        while let Some(a) = ancestor {
            if a == child {
                return false;
            }
            ancestor = self.parent(a);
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
