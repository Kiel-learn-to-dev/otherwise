use super::{Broker, Error, Url};
use ureq::http::HeaderMap;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Credentials {
    SameOrigin,
    Omit,
    Include,
}

fn single<'a>(headers: &'a HeaderMap, key: &str) -> Result<&'a str, Error> {
    let mut values = headers.get_all(key).iter();
    let value = values
        .next()
        .and_then(|h| h.to_str().ok())
        .ok_or(Error::Denied)?;
    if values.next().is_some() {
        return Err(Error::Denied);
    }
    Ok(value)
}
pub(super) fn validate(
    headers: &HeaderMap,
    origin: &str,
    credentials: Credentials,
) -> Result<(), Error> {
    let allow = single(headers, "access-control-allow-origin")?;
    if allow != origin && !(allow == "*" && credentials != Credentials::Include) {
        return Err(Error::Denied);
    }
    if credentials == Credentials::Include
        && single(headers, "access-control-allow-credentials")? != "true"
    {
        return Err(Error::Denied);
    }
    Ok(())
}
impl Broker {
    pub(super) fn preflight(
        &self,
        url: &Url,
        origin: &str,
        post: bool,
        credentials: Credentials,
    ) -> Result<(), Error> {
        let method = if post { "POST" } else { "GET" };
        let reply = self
            .0
            .options(url.as_str())
            .header("Origin", origin)
            .header("Access-Control-Request-Method", method)
            .call()
            .map_err(|_| Error::Transport)?;
        if !reply.status().is_success() {
            return Err(Error::Denied);
        }
        validate(reply.headers(), origin, credentials)?;
        if !single(reply.headers(), "access-control-allow-methods")?
            .split(',')
            .any(|m| m.trim() == method)
        {
            return Err(Error::Denied);
        }
        Ok(())
    }
}

#[test]
fn wildcard_or_duplicate_cannot_grant_credentials() {
    let mut headers = HeaderMap::new();
    let origin = "https://example.com";
    headers.insert("access-control-allow-origin", "*".parse().unwrap());
    headers.insert("access-control-allow-credentials", "true".parse().unwrap());
    assert!(validate(&headers, origin, Credentials::Include).is_err());
    assert!(validate(&headers, origin, Credentials::Omit).is_ok());
    headers.insert("access-control-allow-origin", origin.parse().unwrap());
    assert!(validate(&headers, origin, Credentials::Include).is_ok());
    headers.append("access-control-allow-origin", origin.parse().unwrap());
    assert!(validate(&headers, origin, Credentials::Include).is_err());
}
