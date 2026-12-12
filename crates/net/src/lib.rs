#![forbid(unsafe_code)]
use std::time::Duration;
use url::{Host, Url};

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Denied,
    Redirect,
    Transport,
    Status,
    Body,
}
pub struct Page {
    pub address: String,
    pub html: String,
}
impl std::fmt::Debug for Page {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Page { redacted }")
    }
}
#[derive(Clone)]
pub struct Broker(ureq::Agent);
impl Default for Broker {
    fn default() -> Self {
        Self::new()
    }
}

fn check(url: &Url) -> Result<(), Error> {
    if url.scheme() != "http"
        || !matches!(url.host(),Some(Host::Ipv4(ip)) if ip==std::net::Ipv4Addr::LOCALHOST)
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port() == Some(0)
    {
        return Err(Error::Denied);
    }
    Ok(())
}

impl Broker {
    pub fn new() -> Self {
        let config = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .max_redirects_will_error(false)
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(5)))
            .build();
        Self(config.into())
    }
    pub fn get(&self, address: &str) -> Result<Page, Error> {
        let mut url = Url::parse(address).map_err(|_| Error::Denied)?;
        for _ in 0..=5 {
            check(&url)?;
            url.set_fragment(None);
            let mut response = self
                .0
                .get(url.as_str())
                .call()
                .map_err(|_| Error::Transport)?;
            match response.status().as_u16() {
                301 | 302 | 303 | 307 | 308 => {
                    let location = response
                        .headers()
                        .get("location")
                        .and_then(|v| v.to_str().ok())
                        .ok_or(Error::Redirect)?;
                    url = url.join(location).map_err(|_| Error::Redirect)?;
                }
                200 => {
                    let bytes = response
                        .body_mut()
                        .with_config()
                        .limit(65536)
                        .read_to_vec()
                        .map_err(|_| Error::Body)?;
                    return Ok(Page {
                        address: url.into(),
                        html: String::from_utf8(bytes).map_err(|_| Error::Body)?,
                    });
                }
                _ => return Err(Error::Status),
            }
        }
        Err(Error::Redirect)
    }
}
