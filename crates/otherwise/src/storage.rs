pub(crate) static STORE: std::sync::LazyLock<std::sync::Mutex<Storage>> =
    std::sync::LazyLock::new(Default::default);
use ipc::Error;
use std::collections::HashMap;
pub(crate) type Area = Vec<(String, String)>;

#[derive(Default)]
pub struct Storage(HashMap<(String, Option<u64>), Area>);
impl Storage {
    pub(crate) fn persistent(&self) -> Vec<(String, Area)> {
        self.0
            .iter()
            .filter(|((_, tab), _)| tab.is_none())
            .map(|((origin, _), entries)| (origin.clone(), entries.clone()))
            .collect()
    }
    pub fn close(&mut self, tab: u64) {
        self.0.retain(|(_, owner), _| *owner != Some(tab));
    }
    /// Scope 0 shares an origin, scope 1 is restricted to one tab.
    pub fn apply(
        &mut self,
        origin: &str,
        tab: u64,
        scope: u8,
        action: u8,
        key: &str,
        value: &str,
    ) -> Result<Option<String>, Error> {
        let owner = match scope {
            0 => None,
            1 => Some(tab),
            _ => return Err(Error::Permission),
        };
        let area = (origin.to_owned(), owner);
        if key.len() > 4096 || value.len() > 65536 {
            return Err(Error::Size);
        }
        if action == 3 {
            self.0.remove(&area);
            return Ok(None);
        }
        if !self.0.contains_key(&area) {
            if action != 1 {
                return match action {
                    0 | 2 | 5 => Ok(None),
                    4 => Ok(Some("0".into())),
                    _ => Err(Error::Permission),
                };
            }
            if self.0.len() >= 128 {
                return Err(Error::Size);
            }
        }
        let entries = self.0.entry(area.clone()).or_default();
        let index = entries.iter().position(|(name, _)| name == key);
        match action {
            0 => return Ok(index.map(|i| entries[i].1.clone())),
            1 => {
                let used = entries
                    .iter()
                    .filter(|(name, _)| name != key)
                    .map(|(k, v)| k.len() + v.len())
                    .sum::<usize>();
                if used + key.len() + value.len() > 262144
                    || (index.is_none() && entries.len() >= 1024)
                {
                    return Err(Error::Size);
                }
                if let Some(i) = index {
                    entries[i].1 = value.to_owned()
                } else {
                    entries.push((key.to_owned(), value.to_owned()))
                }
            }
            2 => {
                if let Some(i) = index {
                    entries.remove(i);
                    if entries.is_empty() {
                        self.0.remove(&area);
                    }
                }
            }
            4 => return Ok(Some(entries.len().to_string())),
            5 => {
                return Ok(key
                    .parse::<usize>()
                    .ok()
                    .and_then(|i| entries.get(i))
                    .map(|(k, _)| k.clone()));
            }
            _ => return Err(Error::Permission),
        }
        Ok(None)
    }
}
#[test]
fn partitions_and_quota() {
    let mut db = Storage::default();
    let a = "https://a.test";
    let b = "https://b.test";
    let run = |db: &mut Storage, origin: &str, tab, area, action, key: &str, value: &str| {
        db.apply(origin, tab, area, action, key, value)
    };
    for scope in [0, 1] {
        assert_eq!(run(&mut db, a, 1, scope, 1, "k", "v"), Ok(None));
        assert_eq!(run(&mut db, b, 1, scope, 0, "k", ""), Ok(None));
        assert_eq!(
            run(&mut db, a, 2, scope, 0, "k", ""),
            Ok((scope == 0).then(|| "v".to_owned()))
        );
        assert!(run(&mut db, a, 1, scope, 1, "k", &"x".repeat(65537)).is_err());
        assert_eq!(run(&mut db, a, 1, scope, 0, "k", ""), Ok(Some("v".into())));
    }
    db.close(1);
    assert_eq!(run(&mut db, a, 1, 1, 0, "k", ""), Ok(None));
    assert_eq!(run(&mut db, a, 1, 0, 4, "", ""), Ok(Some("1".into())));
    assert_eq!(run(&mut db, a, 1, 0, 2, "k", ""), Ok(None));
    assert_eq!(run(&mut db, a, 1, 0, 4, "", ""), Ok(Some("0".into())));
}
