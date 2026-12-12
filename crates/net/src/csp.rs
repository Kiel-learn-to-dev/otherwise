//! Conservative CSP subset. Unsupported policies disable scripting.
use ureq::http::HeaderMap;

#[derive(Clone, Copy, Default)]
pub enum Connect {
    #[default]
    Deny,
    SameOrigin,
    Any,
}
impl Connect {
    pub fn permits(self, base: &str, path: &str) -> bool {
        match self {
            Self::Deny => false,
            Self::SameOrigin => super::resolve_link(base, path).is_some(),
            Self::Any => true,
        }
    }
}
pub(crate) fn policy(headers: &HeaderMap) -> (bool, Connect) {
    let mut connect = Connect::Any;
    for header in headers.get_all("content-security-policy") {
        let Ok(value) = header.to_str() else {
            return (false, Connect::Deny);
        };
        for directive in value.split(';') {
            let mut words = directive.split_ascii_whitespace();
            let Some(name) = words.next() else { continue };
            if !name.eq_ignore_ascii_case("connect-src") {
                return (false, Connect::Deny);
            }
            match (words.next(), words.next()) {
                (Some("'self'"), None) if !matches!(connect, Connect::Deny) => {
                    connect = Connect::SameOrigin
                }
                (Some("*"), None) => {}
                _ => connect = Connect::Deny,
            }
        }
    }
    (true, connect)
}

#[test]
fn intersect() {
    let mut headers = HeaderMap::new();
    headers.append(
        "content-security-policy",
        "connect-src 'self'".parse().unwrap(),
    );
    headers.append("content-security-policy", "connect-src *".parse().unwrap());
    let (run, c) = policy(&headers);
    assert!(run && c.permits("http://127.0.0.1/", "/local"));
    assert!(!c.permits("http://127.0.0.1/", "http://127.0.0.1:81/"));
    headers.append(
        "content-security-policy",
        "default-src 'none'".parse().unwrap(),
    );
    assert!(!policy(&headers).0);
}
