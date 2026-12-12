#![forbid(unsafe_code)]
#[cfg(test)]
mod tests;
use std::io::{self, Read, Write};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Document {
    pub tab: u64,
    pub id: u64,
    pub generation: u64,
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Hello = 1,
    Ready,
    Parse,
    Article,
    Viewport,
    Frame,
    ScriptPolicy,
    ModuleRequest,
    ModuleSource,
    Cosmetics,
}

impl Kind {
    fn check(self, len: usize) -> Result<(), Error> {
        let limit = match self {
            Self::Hello | Self::Ready => 0,
            Self::Parse | Self::ModuleSource => 65536,
            Self::ModuleRequest => 2048,
            Self::ScriptPolicy => 1,
            Self::Viewport => 4,
            Self::Article | Self::Frame | Self::Cosmetics => 262144,
        };
        if len > limit {
            Err(Error::Size)
        } else {
            Ok(())
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Version,
    Permission,
    Owner,
    Stale,
    Size,
    Truncated,
    Transport(io::ErrorKind),
}
impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        match e.kind() {
            io::ErrorKind::UnexpectedEof => Self::Truncated,
            k => Self::Transport(k),
        }
    }
}

// One outstanding operation per connection. Frame limits also bound payload memory.
pub fn queue<T>() -> (SyncSender<T>, Receiver<T>) {
    sync_channel(1)
}

const MAGIC: &[u8; 4] = b"OWB1";
pub fn send(w: &mut impl Write, doc: Document, kind: Kind, data: &[u8]) -> Result<(), Error> {
    kind.check(data.len())?;
    w.write_all(MAGIC)?;
    w.write_all(&[kind as u8])?;
    for id in [doc.tab, doc.id, doc.generation] {
        w.write_all(&id.to_le_bytes())?;
    }
    w.write_all(&(data.len() as u32).to_le_bytes())?;
    w.write_all(data)?;
    w.flush()?;
    Ok(())
}

fn field<const N: usize>(r: &mut impl Read) -> Result<[u8; N], Error> {
    let mut bytes = [0; N];
    r.read_exact(&mut bytes)?;
    Ok(bytes)
}

/// The caller grants exactly one operation for this connection and protocol step.
/// A failed check invalidates the stream. Never attempt to resynchronize it.
pub fn receive(r: &mut impl Read, doc: Document, allowed: Kind) -> Result<Vec<u8>, Error> {
    if field::<4>(r)? != *MAGIC {
        return Err(Error::Version);
    }
    if field::<1>(r)?[0] != allowed as u8 {
        return Err(Error::Permission);
    }
    if u64::from_le_bytes(field(r)?) != doc.tab || u64::from_le_bytes(field(r)?) != doc.id {
        return Err(Error::Owner);
    }
    if u64::from_le_bytes(field(r)?) != doc.generation {
        return Err(Error::Stale);
    }
    let len = u32::from_le_bytes(field(r)?) as usize;
    allowed.check(len)?;
    let mut data = vec![0; len];
    r.read_exact(&mut data)?;
    Ok(data)
}
