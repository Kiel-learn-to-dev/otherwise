use ipc::{Document, Error};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

/// Host-only authority. Its URL comes from a completed broker navigation.
pub(crate) struct Authority {
    owner: Document,
    base: String,
    origin: String,
    live: Arc<AtomicBool>,
}
impl Authority {
    pub fn new(owner: Document, url: &str, live: Arc<AtomicBool>) -> Result<Self, Error> {
        Ok(Self {
            owner,
            base: otherwise_net::local_address(url).ok_or(Error::Permission)?,
            origin: otherwise_net::local_origin(url).ok_or(Error::Permission)?,
            live,
        })
    }
    pub fn origin(&self, doc: Document) -> Result<&str, Error> {
        if self.owner.id != doc.id || self.owner.tab != doc.tab {
            return Err(Error::Owner);
        }
        if self.owner.generation != doc.generation || !self.live.load(Ordering::Acquire) {
            return Err(Error::Stale);
        }
        Ok(&self.origin)
    }
    pub fn base(&self, doc: Document) -> Result<&str, Error> {
        self.origin(doc)?;
        Ok(&self.base)
    }
}

#[test]
fn document_authority() {
    let owner = Document {
        tab: 1,
        id: 2,
        generation: 3,
    };
    let live = Arc::new(AtomicBool::new(true));
    let policy = Authority::new(owner, "http://127.0.0.1:8181/path?a=b", live.clone()).unwrap();
    assert_eq!(policy.origin(owner).unwrap(), "http://127.0.0.1:8181");
    assert_eq!(
        policy.base(Document {
            generation: 4,
            ..owner
        }),
        Err(Error::Stale)
    );
    assert_eq!(policy.base(Document { tab: 2, ..owner }), Err(Error::Owner));
    assert!(Authority::new(owner, "http://127.0.0.1@example.com/", live.clone()).is_err());
    assert!(Authority::new(owner, "otherwise:river", live.clone()).is_err());
    live.store(false, Ordering::Release);
    assert_eq!(policy.base(owner), Err(Error::Stale));
}
