//! In-memory host cookies. Loopback ports are isolated intentionally.
use cookie::{
    Cookie, SameSite,
    time::{Duration, OffsetDateTime},
};
use url::Url;

#[derive(Default)]
pub(crate) struct Jar(Vec<Entry>);
struct Entry {
    origin: String,
    path: String,
    pair: String,
    expires: Option<OffsetDateTime>,
    same_site: SameSite,
    http_only: bool,
    secure: bool,
}
fn matches_path(request: &str, path: &str) -> bool {
    request
        .strip_prefix(path)
        .is_some_and(|tail| tail.is_empty() || path.ends_with('/') || tail.starts_with('/'))
}
impl Jar {
    pub fn set(&mut self, url: &Url, line: &str, script: bool) {
        if line.len() > 4096 || !line.is_ascii() || line.bytes().any(|b| b.is_ascii_control()) {
            return;
        }
        let Ok(c) = Cookie::parse(line) else { return };
        let name = c.name();
        let secure = c.secure() == Some(true);
        let http_only = c.http_only() == Some(true);
        let same_site = c.same_site().unwrap_or(SameSite::Lax);
        if name.is_empty()
            || name.bytes().any(|b| b"()<>@,;:\\\"/[]?={} ".contains(&b))
            || c.value().bytes().any(|b| b" ,;\\".contains(&b))
            || c.domain().is_some_and(|host| Some(host) != url.host_str())
            || (secure && url.scheme() != "https")
            || (http_only && script)
            || (!secure && same_site == SameSite::None)
            || c.partitioned() == Some(true)
        {
            return;
        }
        let lower = name.to_ascii_lowercase();
        if (lower.starts_with("__secure-") || lower.starts_with("__host-")) && !secure {
            return;
        }
        if lower.starts_with("__host-") && (c.domain().is_some() || c.path() != Some("/")) {
            return;
        }
        if (lower.starts_with("__http-") || lower.starts_with("__host-http-"))
            && (!http_only || !secure)
        {
            return;
        }
        let now = OffsetDateTime::now_utc();
        self.0.retain(|v| v.expires.is_none_or(|t| t > now));
        let origin = url.origin().ascii_serialization();
        let path = c.path().filter(|p| p.starts_with('/')).unwrap_or_else(|| {
            url.path()
                .rsplit_once('/')
                .map(|(p, _)| p)
                .filter(|p| !p.is_empty())
                .unwrap_or("/")
        });
        let index = self.0.iter().position(|it| {
            it.origin == origin
                && it.path == path
                && it.pair.split_once('=').is_some_and(|(k, _)| k == name)
        });
        if script && index.is_some_and(|i| self.0[i].http_only) {
            return;
        }
        let expires = c
            .max_age()
            .map(|age| now.saturating_add(age.min(Duration::days(400))))
            .or_else(|| c.expires_datetime());
        if expires.is_some_and(|t| t <= now) {
            if let Some(i) = index {
                self.0.remove(i);
            }
            return;
        }
        let entry = Entry {
            origin,
            path: path.to_owned(),
            pair: format!("{name}={}", c.value()),
            expires,
            same_site,
            http_only,
            secure,
        };
        if let Some(i) = index {
            self.0[i] = entry
        } else if self.0.len() < 512
            && self.0.iter().filter(|v| v.origin == entry.origin).count() < 64
        {
            self.0.push(entry)
        }
    }
    pub fn header(&self, url: &Url, cross_site: bool, navigation: bool, script: bool) -> String {
        let origin = url.origin().ascii_serialization();
        let now = OffsetDateTime::now_utc();
        let mut entries: Vec<_> = self
            .0
            .iter()
            .filter(|v| {
                origin == v.origin
                    && (!script || !v.http_only)
                    && matches_path(url.path(), &v.path)
                    && v.expires.is_none_or(|t| t > now)
                    && (!cross_site
                        || v.same_site == SameSite::None
                        || (navigation && v.same_site == SameSite::Lax))
            })
            .collect();
        entries.sort_by_key(|v| std::cmp::Reverse(v.path.len()));
        let mut result = String::new();
        for v in entries {
            if result.len() + v.pair.len() + 2 > 8192 {
                break;
            }
            if !result.is_empty() {
                result.push_str("; ")
            }
            result.push_str(&v.pair);
        }
        result
    }
}

pub type Record = (String, String, String, i64, u8, bool, bool);

impl super::Broker {
    pub fn persistent_cookies(&self) -> Result<Vec<Record>, super::Error> {
        let now = OffsetDateTime::now_utc();
        let jar = self.3.lock().map_err(|_| super::Error::Denied)?;
        Ok(jar
            .0
            .iter()
            .filter_map(|e| {
                let expiry = e.expires.filter(|t| *t > now)?;
                let mode = match e.same_site {
                    SameSite::Lax => 0,
                    SameSite::Strict => 1,
                    SameSite::None => 2,
                };
                Some((
                    e.origin.clone(),
                    e.path.clone(),
                    e.pair.clone(),
                    expiry.unix_timestamp(),
                    mode,
                    e.http_only,
                    e.secure,
                ))
            })
            .collect())
    }
    pub fn restore_cookies(&self, records: Vec<Record>) -> Result<(), super::Error> {
        use super::Error::Denied;
        if records.len() > 512 {
            return Err(Denied);
        }
        let mut jar = Jar::default();
        let now = OffsetDateTime::now_utc();
        for (origin, path, pair, expires, mode, http_only, secure) in records {
            let expiry = OffsetDateTime::from_unix_timestamp(expires).map_err(|_| Denied)?;
            if expiry <= now {
                continue;
            }
            if super::local_origin(&origin).as_deref() != Some(&origin)
                || !path.starts_with('/')
                || path.len() > 4096
                || path.bytes().any(|b| b.is_ascii_control())
                || pair.contains(';')
            {
                return Err(Denied);
            }
            let url = Url::parse(&origin).map_err(|_| Denied)?;
            let mut line = pair.clone();
            if secure {
                line.push_str("; Secure")
            }
            if http_only {
                line.push_str("; HttpOnly")
            }
            if pair.to_ascii_lowercase().starts_with("__host-") {
                if path != "/" {
                    return Err(Denied);
                }
                line.push_str("; Path=/");
            }
            line.push_str(match mode {
                0 => "",
                1 => "; SameSite=Strict",
                2 => "; SameSite=None",
                _ => return Err(Denied),
            });
            let mut single = Jar::default();
            single.set(&url, &line, false);
            let mut entry = single.0.pop().ok_or(Denied)?;
            if entry.pair != pair || jar.0.iter().filter(|e| e.origin == origin).count() >= 64 {
                return Err(Denied);
            }
            entry.path = path;
            entry.expires = Some(expiry);
            jar.0.push(entry);
        }
        *self.3.lock().map_err(|_| Denied)? = jar;
        Ok(())
    }
}

#[test]
fn origin_visibility_and_expiry() {
    let mut jar = Jar::default();
    let a = Url::parse("https://127.0.0.1:4001/account/start").unwrap();
    let b = Url::parse("https://127.0.0.1:4002/account/start").unwrap();
    for line in [
        "a=1; HttpOnly; SameSite=Strict",
        "b=2; Path=/; SameSite=Lax",
        "c=3; SameSite=None; Secure",
        "d=4; SameSite=None",
        "e=old; Expires=Wed, 09 Jun 2021 10:18:14 GMT",
        "__Host-bad=1; Secure",
        "__Secure-bad=2",
    ] {
        jar.set(&a, line, false);
    }
    jar.set(&a, "a=0; Max-Age=0", true);
    assert!(jar.header(&b, false, true, false).is_empty());
    assert_eq!(jar.header(&a, false, true, false), "a=1; c=3; b=2");
    assert_eq!(jar.header(&a, false, true, true), "c=3; b=2");
    assert_eq!(jar.header(&a, true, true, false), "c=3; b=2");
    assert_eq!(jar.header(&a, true, false, false), "c=3");
    assert_eq!(
        jar.header(&a.join("/accounts").unwrap(), false, true, false),
        "b=2"
    );
    jar.set(&a, "a=1; Max-Age=0", false);
    assert_eq!(jar.header(&a, false, true, false), "c=3; b=2");
}

#[test]
fn session_exclusion_and_absolute_expiry() {
    let broker = super::Broker::new();
    let base = "https://127.0.0.1:4455/";
    let mut jar = broker.3.lock().unwrap();
    let url = Url::parse(base).unwrap();
    jar.set(
        &url,
        "a=1; Max-Age=30; Secure; HttpOnly; SameSite=Strict",
        false,
    );
    jar.set(&url, "b=2", false);
    drop(jar);
    let mut records = broker.persistent_cookies().unwrap();
    assert_eq!(records.len(), 1);
    let next = super::Broker::new();
    next.restore_cookies(records.clone()).unwrap();
    assert!(next.persistent_cookies().unwrap() == records);
    assert!(next.script_cookie(base, None).unwrap().unwrap().is_empty());
    records[0].3 = 1;
    next.restore_cookies(records).unwrap();
    assert!(next.persistent_cookies().unwrap().is_empty());
}
