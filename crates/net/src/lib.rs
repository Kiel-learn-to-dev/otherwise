#![forbid(unsafe_code)]
use std::time::Duration;
mod cookies;
pub use cookies::Record as CookieRecord;
mod csp;
pub use csp::Connect;
use url::{Host, Url};

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Denied,
    Blocked,
    Redirect,
    Transport,
    Tls,
    Status,
    Body,
}
pub struct Response {
    pub status: u16,
    pub body: String,
    pub url: String,
}
pub struct Page {
    status: u16,
    pub address: String,
    pub html: String,
    pub allow_scripts: bool,
    pub connect: Connect,
    pub cosmetics: String,
}
impl std::fmt::Debug for Page {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Page { redacted }")
    }
}
#[derive(Clone)]
pub struct Broker(
    ureq::Agent,
    std::sync::Arc<filters::Store>,
    std::sync::Arc<std::sync::RwLock<std::collections::HashSet<String>>>,
    std::sync::Arc<std::sync::Mutex<cookies::Jar>>,
    std::sync::Arc<std::sync::Mutex<std::collections::HashSet<String>>>,
);
fn site(address: &str) -> Option<String> {
    let url = Url::parse(address).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    Some(url.host_str()?.to_owned())
}
mod cors;
pub use cors::Credentials;
enum Resource<'a> {
    Document,
    Module(&'a str),
    Stylesheet(&'a str),
    Fetch(&'a str, Option<&'a str>, Credentials),
}
impl Default for Broker {
    fn default() -> Self {
        Self::new()
    }
}

/// Reject oversized documents before parsing, including after character decoding.
pub const MAX_DOCUMENT: usize = 4 << 20;

fn public_domain(name: &str) -> bool {
    let name = name.trim_end_matches('.');
    name.contains('.')
        && name.len() <= 253
        && !name.ends_with(".local")
        && !name.ends_with(".localhost")
        && !name.ends_with(".internal")
        && !name.ends_with(".lan")
}

/// Loopback fixtures may use HTTP or HTTPS. Internet hosts must use HTTPS on the
/// default port with a public-looking domain name, never a raw IP address.
fn check(url: &Url) -> Result<(), Error> {
    let host_ok = match url.host() {
        Some(Host::Ipv4(ip)) => ip == std::net::Ipv4Addr::LOCALHOST,
        Some(Host::Domain(name)) => {
            url.scheme() == "https" && matches!(url.port(), None | Some(443)) && public_domain(name)
        }
        _ => false,
    };
    if url.as_str().len() > 4096
        || !matches!(url.scheme(), "http" | "https")
        || !host_ok
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port() == Some(0)
    {
        return Err(Error::Denied);
    }
    Ok(())
}

fn provider() -> std::sync::Arc<rustls::crypto::CryptoProvider> {
    #[expect(
        deprecated,
        reason = "ring has no hybrid PQ groups. Certificates are verified against the WebPki root store."
    )]
    let provider = rustls::crypto::ring::default_provider();
    std::sync::Arc::new(provider)
}

impl Broker {
    pub fn new() -> Self {
        Self::with_roots(ureq::tls::RootCerts::WebPki)
    }
    fn with_roots(roots: ureq::tls::RootCerts) -> Self {
        let tls = ureq::tls::TlsConfig::builder()
            .root_certs(roots)
            .unversioned_rustls_crypto_provider(provider())
            .build();
        let config = ureq::Agent::config_builder()
            .user_agent("Otherwise/0.1")
            .tls_config(tls)
            .proxy(None)
            .max_redirects(0)
            .max_redirects_will_error(false)
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(20)))
            .build();
        Self(
            config.into(),
            std::sync::Arc::new(filters::Store::new(
                filters::Filters::parse("/ads.js$script\n/tracker.js$script"),
                None,
            )),
            Default::default(),
            Default::default(),
            Default::default(),
        )
    }
    pub fn exempt(&self, address: &str) -> bool {
        site(address).is_some_and(|host| self.2.read().is_ok_and(|sites| sites.contains(&host)))
    }
    pub fn toggle_exception(&self, address: &str) {
        if let Some(host) = site(address)
            && let Ok(mut sites) = self.2.write()
            && !sites.remove(&host)
        {
            sites.insert(host);
        }
    }
    pub fn with_filters(mut self, filters: filters::Filters) -> Self {
        self.1 = std::sync::Arc::new(filters::Store::new(filters, None));
        self
    }
    pub fn with_filter_directory(mut self, dir: std::path::PathBuf) -> Self {
        self.1 = std::sync::Arc::new(filters::Store::new(
            filters::Filters::parse("/ads.js$script\n/tracker.js$script"),
            Some(dir),
        ));
        self
    }
    pub fn refresh(&self, dir: &std::path::Path) -> std::io::Result<()> {
        self.1.refresh(dir, true)
    }
    pub fn get(&self, address: &str) -> Result<Page, Error> {
        self.get_while(address, || true)
    }
    pub fn get_while(&self, address: &str, active: impl Fn() -> bool) -> Result<Page, Error> {
        self.fetch(address, active, Resource::Document)
    }
    pub fn module(
        &self,
        base: &str,
        path: &str,
        active: impl Fn() -> bool,
    ) -> Result<String, Error> {
        if path.len() > 2048
            || !path
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._-/".contains(&c))
            || path.split('/').any(|s| matches!(s, "" | "." | ".."))
        {
            return Err(Error::Denied);
        }
        let target = resolve_link(base, path).ok_or(Error::Denied)?;
        Ok(self.fetch(&target, active, Resource::Module(base))?.html)
    }
    pub fn subresource(
        &self,
        base: &str,
        path: &str,
        stylesheet: bool,
        active: impl Fn() -> bool,
    ) -> Result<String, Error> {
        if path.trim().is_empty() || path.len() > 2048 {
            return Err(Error::Denied);
        }
        let target = resolve_link(base, path).ok_or(Error::Denied)?;
        let resource = if stylesheet {
            Resource::Stylesheet(base)
        } else {
            Resource::Module(base)
        };
        Ok(self.fetch(&target, active, resource)?.html)
    }
    pub fn script_cookie(&self, base: &str, set: Option<&str>) -> Result<Option<String>, Error> {
        let url = Url::parse(base).map_err(|_| Error::Denied)?;
        check(&url)?;
        let mut jar = self.3.lock().map_err(|_| Error::Denied)?;
        if let Some(line) = set {
            jar.set(&url, line, true);
            Ok(None)
        } else {
            Ok(Some(jar.header(&url, false, false, true)))
        }
    }
    pub fn request(
        &self,
        base: &str,
        path: &str,
        post: Option<&str>,
        active: impl Fn() -> bool,
    ) -> Result<Response, Error> {
        if post.is_some_and(|s| s.len() > 65536) || path.len() > 4096 {
            return Err(Error::Body);
        }
        let target = resolve_link(base, path).ok_or(Error::Denied)?;
        self.cors(base, &target, post, Credentials::SameOrigin, active)
    }
    pub fn cors(
        &self,
        base: &str,
        path: &str,
        post: Option<&str>,
        credentials: Credentials,
        active: impl Fn() -> bool,
    ) -> Result<Response, Error> {
        if post.is_some_and(|s| s.len() > 65536) || path.len() > 4096 {
            return Err(Error::Body);
        }
        let base_url = Url::parse(base).map_err(|_| Error::Denied)?;
        check(&base_url)?;
        let target = base_url.join(path).map_err(|_| Error::Denied)?;
        check(&target)?;
        if base_url.scheme() == "https" && target.scheme() != "https" {
            return Err(Error::Denied);
        }
        let page = self.fetch(
            target.as_str(),
            active,
            Resource::Fetch(base, post, credentials),
        )?;
        Ok(Response {
            body: page.html,
            status: page.status,
            url: page.address,
        })
    }
    fn fetch(
        &self,
        address: &str,
        active: impl Fn() -> bool,
        resource: Resource<'_>,
    ) -> Result<Page, Error> {
        let mut url = Url::parse(address).map_err(|_| Error::Denied)?;
        let filters = self
            .1
            .snapshot(matches!(resource, Resource::Document))
            .map_err(|_| Error::Denied)?;
        let is_fetch = matches!(resource, Resource::Fetch(..));
        let post = if let Resource::Fetch(_, body, _) = resource {
            body
        } else {
            None
        };
        let mut cross_site = false;
        for _ in 0..=5 {
            if !active() {
                return Err(Error::Denied);
            }
            check(&url)?;
            url.set_fragment(None);
            let (source, kind) = match resource {
                Resource::Document => (url.as_str(), "document"),
                Resource::Module(base) => (base, "script"),
                Resource::Stylesheet(base) => (base, "stylesheet"),
                Resource::Fetch(base, _, _) => (base, "xmlhttprequest"),
            };
            let exempt = self.exempt(source);
            if !exempt
                && filters.blocks_method(
                    url.as_str(),
                    source,
                    kind,
                    if post.is_some() { "POST" } else { "GET" },
                )
            {
                return Err(Error::Blocked);
            }
            let subresource = matches!(resource, Resource::Module(_) | Resource::Stylesheet(_));
            let origin = local_origin(source).ok_or(Error::Denied)?;
            let cross = is_fetch && origin != url.origin().ascii_serialization();
            let credentials = match resource {
                Resource::Fetch(_, _, c) => c,
                _ => Credentials::Include,
            };
            let use_cookies = credentials == Credentials::Include
                || (!cross && credentials == Credentials::SameOrigin);
            if cross {
                if !self
                    .4
                    .lock()
                    .map_err(|_| Error::Denied)?
                    .contains(&url.origin().ascii_serialization())
                {
                    return Err(Error::Denied);
                }
                if !exempt && filters.blocks_method(url.as_str(), source, kind, "OPTIONS") {
                    return Err(Error::Blocked);
                }
                self.preflight(&url, &origin, post.is_some(), credentials)?;
                if !active() {
                    return Err(Error::Denied);
                }
            }
            let cookie = if !use_cookies {
                String::new()
            } else {
                self.3.lock().map_err(|_| Error::Denied)?.header(
                    &url,
                    cross_site || cross,
                    !subresource && !is_fetch,
                    false,
                )
            };
            let response = if let Some(body) = post {
                let mut req = self
                    .0
                    .post(url.as_str())
                    .header("Origin", local_origin(source).ok_or(Error::Denied)?)
                    .header("Content-Type", "text/plain;charset=UTF-8");
                if !cookie.is_empty() {
                    req = req.header("Cookie", cookie)
                }
                req.send(body.as_bytes())
            } else {
                let mut request = self.0.get(url.as_str());
                if cross {
                    request = request.header("Origin", origin.as_str());
                }
                if !cookie.is_empty() {
                    request = request.header("Cookie", cookie)
                }
                request.call()
            };
            let mut response = response.map_err(|err| match err {
                ureq::Error::Tls(_) | ureq::Error::Rustls(_) => Error::Tls,
                ureq::Error::Io(e)
                    if e.kind() == std::io::ErrorKind::InvalidData && url.scheme() == "https" =>
                {
                    Error::Tls
                }
                _ => Error::Transport,
            })?;
            if !active() {
                return Err(Error::Denied);
            }
            if cross {
                cors::validate(response.headers(), &origin, credentials)?
            }
            if use_cookies {
                let mut jar = self.3.lock().map_err(|_| Error::Denied)?;
                for value in response.headers().get_all("set-cookie").iter().take(64) {
                    if let Ok(line) = value.to_str() {
                        jar.set(&url, line, false)
                    }
                }
            }
            match response.status().as_u16() {
                301 | 302 | 303 | 307 | 308 => {
                    if subresource || post.is_some() {
                        return Err(Error::Denied);
                    }
                    let location = response
                        .headers()
                        .get("location")
                        .and_then(|v| v.to_str().ok())
                        .ok_or(Error::Redirect)?;
                    let target = url.join(location).map_err(|_| Error::Redirect)?;
                    if matches!(url.host(),Some(Host::Domain(_))) && !matches!(target.host(),Some(Host::Domain(_))) {
                        return Err(Error::Denied);
                    }
                    if url.scheme() == "https" && target.scheme() != "https" {
                        return Err(Error::Denied);
                    }
                    if is_fetch && target.origin() != url.origin() {
                        return Err(Error::Denied);
                    }
                    cross_site |= target.origin() != url.origin();
                    url = target;
                }
                status if status == 200 || is_fetch => {
                    let (script_policy, connect) = csp::policy(response.headers());
                    let allow_scripts = script_policy
                        && response
                            .headers()
                            .get("content-type")
                            .and_then(|v| v.to_str().ok())
                            .is_some_and(|v| {
                                v.split(';').next().is_some_and(|mime| {
                                    mime.trim().eq_ignore_ascii_case("text/html")
                                })
                            });
                    if subresource {
                        let mime = response
                            .headers()
                            .get("content-type")
                            .and_then(|v| v.to_str().ok())
                            .and_then(|s| s.split(';').next())
                            .unwrap_or("")
                            .trim()
                            .to_ascii_lowercase();
                        let valid = match resource {
                            Resource::Stylesheet(_) => mime == "text/css",
                            _ => matches!(
                                mime.as_str(),
                                "application/javascript" | "text/javascript"
                            ),
                        };
                        if !valid {
                            return Err(Error::Denied);
                        }
                    }
                    let latin1 = response
                        .headers()
                        .get("content-type")
                        .and_then(|v| v.to_str().ok())
                        .and_then(|v| {
                            v.split(';').skip(1).find_map(|p| {
                                p.trim()
                                    .strip_prefix("charset=")
                                    .map(|c| c.trim_matches('"').to_ascii_lowercase())
                            })
                        })
                        .is_some_and(|c| {
                            matches!(c.as_str(), "iso-8859-1" | "latin1" | "windows-1252")
                        });
                    let cap = if matches!(resource, Resource::Document) {
                        MAX_DOCUMENT
                    } else {
                        65536
                    };
                    let mut bytes = Vec::new();
                    {
                        use std::io::Read;
                        response
                            .body_mut()
                            .as_reader()
                            .take(cap as u64 + 1)
                            .read_to_end(&mut bytes)
                            .map_err(|_| Error::Body)?;
                    }
                    if bytes.len() > cap {
                        return Err(Error::Body);
                    }
                    let html = if latin1 && matches!(resource, Resource::Document) {
                        // Declared Latin-1 maps byte for byte onto Unicode.
                        bytes.iter().map(|&b| char::from(b)).collect()
                    } else {
                        match String::from_utf8(bytes) {
                            Ok(text) => text,
                            Err(error) if matches!(resource, Resource::Document) => {
                                String::from_utf8_lossy(error.as_bytes()).into_owned()
                            }
                            Err(_) => return Err(Error::Body),
                        }
                    };
                    if html.len() > cap {
                        return Err(Error::Body);
                    }
                    if matches!(resource, Resource::Document) && active() {
                        let mut opened = self.4.lock().map_err(|_| Error::Denied)?;
                        if opened.len() < 256 {
                            opened.insert(url.origin().ascii_serialization());
                        }
                    }
                    return Ok(Page {
                        status,
                        cosmetics: if subresource || is_fetch || exempt {
                            String::new()
                        } else {
                            filters.cosmetics(url.as_str())
                        },
                        address: url.into(),
                        allow_scripts,
                        connect,
                        html,
                    });
                }
                _ => return Err(Error::Status),
            }
        }
        Err(Error::Redirect)
    }
}

#[cfg(test)]
mod tls;

pub fn local_origin(input: &str) -> Option<String> {
    let url = Url::parse(input).ok()?;
    check(&url).ok()?;
    Some(url.origin().ascii_serialization())
}
pub fn local_address(input: &str) -> Option<String> {
    let url = Url::parse(input).ok()?;
    check(&url).ok()?;
    Some(url.into())
}
/// Top-level clicks may leave the origin. Never let public pages navigate into
/// the loopback fixture environment. Resource fetches still use resolve_link.
pub fn navigation_target(base:&str,href:&str)->Option<String>{
    let base=Url::parse(base).ok()?;
    check(&base).ok()?;
    let target=base.join(href.trim()).ok()?;
    check(&target).ok()?;
    if base.origin()!=target.origin() && !matches!(target.host(),Some(Host::Domain(_))) {return None;}
    Some(target.into())
}
pub fn resolve_link(base: &str, href: &str) -> Option<String> {
    let base = Url::parse(base).ok()?;
    let target = base.join(href).ok()?;
    if base.origin() != target.origin() {
        return None;
    }
    check(&target).ok()?;
    Some(target.into())
}

pub fn redact_url(raw: &str) -> String {
    let Ok(mut url) = Url::parse(raw) else {
        return "[redacted]".into();
    };
    if !matches!(url.scheme(), "http" | "https") {
        return "[redacted]".into();
    }
    let _ = url.set_username("");
    let _ = url.set_password(None);
    url.set_query(None);
    url.set_fragment(None);
    url.into()
}

pub fn search_url(query: &str) -> Option<String> {
    let trimmed = query.trim();
    if trimmed.is_empty() || trimmed.len() > 1024 || trimmed.chars().any(char::is_control) {
        return None;
    }
    let mut url = Url::parse("https://www.google.com/search").ok()?;
    url.query_pairs_mut().append_pair("q", trimmed);
    Some(url.into())
}

fn bare_domain(text: &str) -> Option<Url> {
    if text.contains(char::is_whitespace) || text.contains("://") || text.starts_with("//") {
        return None;
    }
    let url = Url::parse(&format!("https://{text}")).ok()?;
    match url.host() {
        Some(Host::Domain(name)) if public_domain(name) => Some(url),
        _ => None,
    }
}

/// Turns what the user typed into an address to load. Typed text is only sent anywhere
/// after Enter. Plain words become a Google search, bare domains become HTTPS.
pub fn resolve_address_bar(input: &str, allow_external: bool) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() || trimmed.len() > 4096 || trimmed.chars().any(char::is_control) {
        return None;
    }
    if let Some(local) = local_address(trimmed) {
        let loopback = Url::parse(&local)
            .ok()
            .is_some_and(|u| matches!(u.host(), Some(Host::Ipv4(_))));
        return (allow_external || loopback).then_some(local);
    }
    if !allow_external {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("javascript:")
        || lower.starts_with("data:")
        || lower.starts_with("file:")
        || lower.starts_with("otherwise:")
        || trimmed.contains("://")
    {
        return None;
    }
    if let Some(url) = bare_domain(trimmed) {
        check(&url).ok()?;
        return Some(url.into());
    }
    search_url(trimmed)
}

pub mod filters;

#[cfg(test)]
mod sec_and_nav_tests {
    use super::*;

    #[test]
    fn redacts_secrets_in_urls_and_debug_logs() {
        let secret_url = "https://user:pass1234@127.0.0.1:8443/callback?secret_token=xyz&session_cookie=abc#frag";
        let redacted = redact_url(secret_url);
        assert_eq!(redacted, "https://127.0.0.1:8443/callback");
        for leak in [
            "pass1234",
            "secret_token",
            "xyz",
            "session_cookie",
            "abc",
            "frag",
        ] {
            assert!(!redacted.contains(leak), "leak found: {leak}");
        }
        assert_eq!(redact_url("javascript:alert('secret')"), "[redacted]");

        let page = Page {
            status: 200,
            address: secret_url.into(),
            html: "<p>secret_token=xyz</p>".into(),
            allow_scripts: false,
            connect: Connect::Deny,
            cosmetics: String::new(),
        };
        let dbg = format!("{page:?} {:?}", Error::Tls);
        for leak in [
            "pass1234",
            "secret_token",
            "xyz",
            "session_cookie",
            "127.0.0.1",
        ] {
            assert!(!dbg.contains(leak), "debug log leaked: {leak}");
        }
    }

    #[test]
    fn address_bar_and_vietnamese_search_resolution() {
        let q = search_url("bến đò buổi sớm").unwrap();
        assert!(q.starts_with("https://www.google.com/search?q="));
        assert!(q.contains("b%E1%BA%BFn"));
        assert!(search_url("   ").is_none());

        assert_eq!(
            resolve_address_bar("http://127.0.0.1:8080/news", false).as_deref(),
            Some("http://127.0.0.1:8080/news")
        );
        assert!(resolve_address_bar("https://vnexpress.net/", false).is_none());
        assert!(resolve_address_bar("bến đò", false).is_none());

        assert_eq!(
            resolve_address_bar("https://vnexpress.net/bai-viet", true).as_deref(),
            Some("https://vnexpress.net/bai-viet")
        );
        assert_eq!(
            resolve_address_bar("bến đò buổi sớm", true).as_deref(),
            Some(q.as_str())
        );
        assert!(resolve_address_bar("http://vnexpress.net/", true).is_none());
        assert_eq!(
            resolve_address_bar("vnexpress.net/the-gioi", true).as_deref(),
            Some("https://vnexpress.net/the-gioi")
        );
        assert!(resolve_address_bar("https://192.168.1.1/", true).is_none());
        assert!(resolve_address_bar("https://router.local/", true).is_none());
        assert!(resolve_address_bar("https://example.com:8443/", true).is_none());
        assert!(resolve_address_bar("javascript:alert(1)", true).is_none());
    }
}
