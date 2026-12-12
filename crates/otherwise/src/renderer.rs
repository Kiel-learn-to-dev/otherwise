#![forbid(unsafe_code)]
use ipc::{Document, Error, Kind, receive, send};
use std::{
    io::{self, Read},
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc::{Receiver, TryRecvError},
    time::{Duration, Instant},
};

#[derive(Debug, PartialEq)]
pub enum State {
    Loading,
    Unchanged,
    Ready(String, String),
    Failed,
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
    let (heading, body) = super::article(std::str::from_utf8(&source).map_err(|_| Error::Size)?);
    let mut payload = (heading.len() as u32).to_le_bytes().to_vec();
    payload.extend(heading.as_bytes());
    payload.extend(body.as_bytes());
    send(&mut output, doc, Kind::Article, &payload)?;
    // EOF releases this document if the coordinator exits unexpectedly.
    let _ = input.read(&mut [0])?;
    Ok(())
}

fn decode(bytes: &[u8]) -> Option<State> {
    let (len, text) = bytes.split_at_checked(4)?;
    let title_len = u32::from_le_bytes(len.try_into().ok()?) as usize;
    let (title, body) = std::str::from_utf8(text)
        .ok()?
        .split_at_checked(title_len)?;
    if title.is_empty() || body.is_empty() {
        return None;
    }
    Some(State::Ready(title.into(), body.into()))
}

pub struct Renderer {
    child: Child,
    doc: Document,
    deadline: Instant,
    result: Receiver<(Option<State>, std::process::ChildStdin)>,
    ready: bool,
}
impl Renderer {
    pub fn launch(exe: &Path, doc: Document) -> io::Result<Self> {
        let child = Command::new(exe)
            .arg("--renderer")
            .args([doc.tab, doc.id, doc.generation].map(|n| n.to_string()))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let (tx, result) = ipc::queue();
        let mut renderer = Self {
            doc,
            deadline: Instant::now() + Duration::from_secs(5),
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
                let mut exchange = || -> Result<Vec<u8>, Error> {
                    send(&mut input, doc, Kind::Hello, &[])?;
                    receive(&mut output, doc, Kind::Ready)?;
                    send(&mut input, doc, Kind::Parse, super::RIVER.as_bytes())?;
                    receive(&mut output, doc, Kind::Article)
                };

                let response = exchange().ok().and_then(|bytes| decode(&bytes));
                let _ = tx.try_send((response, input));
            })?;
        Ok(renderer)
    }
    pub fn exited(&mut self) -> bool {
        !matches!(self.child.try_wait(), Ok(None))
    }
    pub fn stop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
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
            Ok((Some(article), input)) => {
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
