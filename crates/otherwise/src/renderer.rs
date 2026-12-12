#![forbid(unsafe_code)]
use ipc::{Document, Error, Kind, receive, send};
use std::{
    io::{self, Read},
    path::Path,
    sync::mpsc::{Receiver, TryRecvError},
    time::{Duration, Instant},
};

#[derive(Debug, PartialEq)]
pub enum State {
    Loading,
    Unchanged,
    Ready(String, String, Vec<String>),
    LocalOnly(String, String),
    Failed,
    Network(otherwise_net::Error),
    Discarded,
}

pub fn worker() -> Result<(), Error> {
    let mut args = std::env::args_os().skip(2);
    let mut number = || {
        args.next()
            .and_then(|s| s.to_str()?.parse().ok())
            .ok_or(Error::Owner)
    };
    let doc = Document {
        tab: number()?,
        id: number()?,
        generation: number()?,
    };
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    receive(&mut input, doc, Kind::Hello)?;
    send(&mut output, doc, Kind::Ready, &[])?;
    let source = receive(&mut input, doc, Kind::Parse)?;
    let article = engine::read_fixture(std::str::from_utf8(&source).map_err(|_| Error::Size)?)
        .ok_or(Error::Size)?;
    let mut payload = Vec::new();
    for value in [article.heading, article.paragraphs.join("\n\n")]
        .into_iter()
        .chain(article.links)
    {
        payload.extend((value.len() as u32).to_le_bytes());
        payload.extend(value.as_bytes());
    }
    send(&mut output, doc, Kind::Article, &payload)?;
    // EOF releases this document if the coordinator exits unexpectedly.
    let _ = input.read(&mut [0])?;
    Ok(())
}

fn decode(mut bytes: &[u8]) -> Option<State> {
    fn take(bytes: &mut &[u8]) -> Option<String> {
        let (prefix, remaining) = bytes.split_at_checked(4)?;
        let len = u32::from_le_bytes(prefix.try_into().ok()?) as usize;
        let (text, rest) = remaining.split_at_checked(len)?;
        *bytes = rest;
        Some(std::str::from_utf8(text).ok()?.to_owned())
    }
    let title = take(&mut bytes)?;
    let body = take(&mut bytes)?;
    if title.is_empty() || body.is_empty() {
        return None;
    }
    let mut links = Vec::new();
    while !bytes.is_empty() {
        if links.len() >= 64 {
            return None;
        }
        let link = take(&mut bytes)?;
        if link.len() > 2048 {
            return None;
        }
        links.push(link);
    }
    Some(State::Ready(title, body, links))
}

pub struct Renderer {
    child: winsandbox::Process,
    doc: Document,
    deadline: Instant,
    result: Receiver<(Option<State>, std::io::PipeWriter, Option<String>)>,
    pub address: Option<String>,
    active: std::sync::Arc<std::sync::atomic::AtomicBool>,
    ready: bool,
}
impl Renderer {
    pub fn launch(exe: &Path, doc: Document) -> io::Result<Self> {
        Self::open(exe, doc, None)
    }
    pub fn open(exe: &Path, doc: Document, address: Option<String>) -> io::Result<Self> {
        let args = format!("--renderer {} {} {}", doc.tab, doc.id, doc.generation);
        let child = winsandbox::launch(exe, &args)?;
        let (tx, result) = ipc::queue();
        let active = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
        let mut renderer = Self {
            active: active.clone(),
            address: None,
            doc,
            deadline: Instant::now() + Duration::from_secs(if address.is_some() { 32 } else { 5 }),
            result,
            ready: false,
            child,
        };
        let mut input = renderer
            .child
            .stdin
            .take()
            .ok_or(io::ErrorKind::BrokenPipe)?;
        let mut output = renderer
            .child
            .stdout
            .take()
            .ok_or(io::ErrorKind::BrokenPipe)?;
        std::thread::Builder::new()
            .name("document-ipc".into())
            .spawn(move || {
                let mut final_url = None;
                let mut exchange = || -> Result<State, Error> {
                    send(&mut input, doc, Kind::Hello, &[])?;
                    receive(&mut output, doc, Kind::Ready)?;
                    let html = if let Some(url) = address.as_deref() {
                        static BROKER: std::sync::OnceLock<otherwise_net::Broker> =
                            std::sync::OnceLock::new();
                        let broker = BROKER.get_or_init(otherwise_net::Broker::new);
                        match broker
                            .get_while(url, || active.load(std::sync::atomic::Ordering::Acquire))
                        {
                            Ok(page) => {
                                final_url = Some(page.address);
                                page.html
                            }
                            Err(err) => return Ok(State::Network(err)),
                        }
                    } else {
                        super::RIVER.to_owned()
                    };
                    send(&mut input, doc, Kind::Parse, html.as_bytes())?;
                    decode(&receive(&mut output, doc, Kind::Article)?).ok_or(Error::Size)
                };

                let response = exchange().ok();
                let _ = tx.try_send((response, input, final_url));
            })?;
        Ok(renderer)
    }
    pub fn exited(&mut self) -> bool {
        !matches!(self.child.wait(Duration::ZERO), Ok(None))
    }
    pub fn stop(&mut self) {
        self.active
            .store(false, std::sync::atomic::Ordering::Release);
        self.child.stop();
    }
    pub fn poll(&mut self, current: Document) -> State {
        if current != self.doc {
            self.stop();
            return State::Discarded;
        }
        if self.exited() {
            return State::Failed;
        }
        if self.ready {
            return State::Unchanged;
        }
        match self.result.try_recv() {
            Ok((Some(article), input, final_url)) => {
                self.address = final_url;
                self.child.stdin = Some(input);
                self.ready = true;
                article
            }
            Err(TryRecvError::Empty) if Instant::now() < self.deadline => State::Loading,
            _ => {
                self.stop();
                State::Failed
            }
        }
    }
}
impl Drop for Renderer {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_article() {
        for bytes in [&[][..], &[255; 8], &[1, 0, 0, 0, 0xc3, 0xa9, 1]] {
            assert_eq!(decode(bytes), None);
        }
    }
}
