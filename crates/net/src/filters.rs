use adblock::{Engine, request::Request};

pub struct Filters(Engine, Vec<String>, Vec<String>);

fn simple(s: &str) -> bool {
    s.len() > 1
        && s.len() <= 256
        && s.starts_with(['.', '#'])
        && s.as_bytes()[1..]
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(b))
}
impl Filters {
    pub fn parse(text: &str) -> Self {
        let mut classes = vec![];
        let mut ids = vec![];
        for selector in text
            .lines()
            .filter_map(|l| l.strip_prefix("##"))
            .filter(|s| simple(s))
        {
            let list = if selector.starts_with('.') {
                &mut classes
            } else {
                &mut ids
            };
            list.push(selector[1..].to_owned());
        }
        let mut set = adblock::FilterSet::new(false);
        set.add_filter_list(text.to_owned(), Default::default());
        Self(Engine::new_with_filter_set(set), classes, ids)
    }
    pub fn cosmetics(&self, url: &str) -> String {
        let rules = self.0.url_cosmetic_resources(url);
        let mut selectors = rules.hide_selectors;
        if !rules.generichide {
            selectors.extend(
                self.0
                    .hidden_class_id_selectors(&self.1, &self.2, &rules.exceptions),
            );
        }
        let mut selectors: Vec<_> = selectors.into_iter().filter(|s| simple(s)).collect();
        selectors.sort_unstable();
        let mut result = String::new();
        for selector in selectors {
            if result.len() + selector.len() + 1 > 262144 {
                break;
            }
            if !result.is_empty() {
                result.push('\n')
            }
            result.push_str(&selector);
        }
        result
    }
    pub fn blocks(&self, url: &str, source: &str, kind: &str) -> bool {
        self.blocks_method(url, source, kind, "GET")
    }
    pub(crate) fn blocks_method(&self, url: &str, source: &str, kind: &str, method: &str) -> bool {
        Request::new(url, source, kind, method)
            .map_or(true, |r| self.0.check_network_request(&r).should_block())
    }
}

use sha2::{Digest, Sha256};
use std::{
    io::{self, Read},
    path::Path,
};

use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};
use std::time::SystemTime;
type Stamp = [Option<(SystemTime, u64)>; 2];

fn stamp(dir: &Path) -> Stamp {
    PINNED.map(|(name, _)| {
        let metadata = dir.join(name).metadata().ok()?;
        Some((metadata.modified().ok()?, metadata.len()))
    })
}

pub(crate) struct Store {
    active: RwLock<Arc<Filters>>,
    directory: Option<PathBuf>,
    checked: Mutex<Option<Stamp>>,
}
impl Store {
    pub fn new(filters: Filters, directory: Option<PathBuf>) -> Self {
        Self {
            active: RwLock::new(Arc::new(filters)),
            directory,
            checked: Mutex::new(None),
        }
    }
    pub fn refresh(&self, dir: &Path, force: bool) -> io::Result<()> {
        let mut last = self
            .checked
            .try_lock()
            .map_err(|_| io::ErrorKind::WouldBlock)?;
        let current = stamp(dir);
        if !force && *last == Some(current) {
            return Ok(());
        }
        *last = Some(current);
        let next = Arc::new(Filters::load(dir)?);
        let previous = {
            let mut active = self.active.write().map_err(|_| io::ErrorKind::Other)?;
            std::mem::replace(&mut *active, next)
        };
        drop(previous);
        Ok(())
    }
    pub fn snapshot(&self, navigation: bool) -> io::Result<Arc<Filters>> {
        if navigation
            && let Some(dir) = &self.directory
            && let Err(err) = self.refresh(dir, false)
            && err.kind() != io::ErrorKind::WouldBlock
        {
            eprintln!("Pinned filter update failed. Keeping previous rules.");
        }
        Ok(self
            .active
            .read()
            .map_err(|_| io::ErrorKind::Other)?
            .clone())
    }
}

const PINNED: [(&str, &str); 2] = [
    (
        "easylist.txt",
        "0EA707CCBD1727E08F7004C4BE9A2F4D743ADE5BBB2BFEA717B01BBE2B5181C7",
    ),
    (
        "abpvn.txt",
        "40C9E6AB9FA067E9A873D9D8DC2A0AE92B87D0A0DC6C8656CE6120B4B4B01EC7",
    ),
];
impl Filters {
    pub fn load(dir: &Path) -> io::Result<Self> {
        let mut text = String::new();
        for (name, hash) in PINNED {
            let start = text.len();
            std::fs::File::open(dir.join(name))?
                .take(4 * 1024 * 1024 + 1)
                .read_to_string(&mut text)?;
            let list = &text.as_bytes()[start..];
            if list.len() > 4 * 1024 * 1024 || format!("{:X}", Sha256::digest(list)) != hash {
                return Err(io::ErrorKind::InvalidData.into());
            }
            text.push('\n');
        }
        Ok(Self::parse(&text))
    }
}

#[test]
#[ignore = "requires the pinned local snapshots"]
fn swap_preserves_inflight() {
    let store = Store::new(Filters::parse("##.old"), None);
    let old = store.snapshot(false).unwrap();
    store
        .refresh(Path::new("../../filters-local"), true)
        .unwrap();
    let new = store.snapshot(false).unwrap();
    assert_eq!(old.cosmetics("https://example.com"), ".old");
    assert!(
        new.cosmetics("https://example.com")
            .lines()
            .any(|s| s == ".ADFooter")
    );
    assert!(
        store
            .refresh(Path::new("../../filters-local/missing"), true)
            .is_err()
    );
    assert!(Arc::ptr_eq(&new, &store.snapshot(false).unwrap()));
}
