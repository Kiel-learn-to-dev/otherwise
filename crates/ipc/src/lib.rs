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
    StorageRequest,
    StorageReply,
    FetchRequest,
    FetchReply,
    WebAuthnRequest,
    WebAuthnReply,
    Activate,
}

impl Kind {
    fn check(self, len: usize) -> Result<(), Error> {
        let limit = match self {
            Self::Hello | Self::Ready => 0,
            Self::Parse => 4 << 20,
            Self::ModuleSource => 65540,
            Self::StorageRequest | Self::FetchRequest | Self::FetchReply => 69640,
            Self::StorageReply => 65541,
            Self::ModuleRequest => 2053,
            Self::ScriptPolicy => 1,
            Self::Viewport => 4,
            Self::Activate => 8,
            Self::WebAuthnRequest | Self::WebAuthnReply => 16384,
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
    Ok(receive_allowed(r, doc, &[allowed])?.1)
}

pub fn send_numbered(
    w: &mut impl Write,
    doc: Document,
    kind: Kind,
    sequence: u32,
    payload: &[u8],
) -> Result<(), Error> {
    kind.check(payload.len().checked_add(4).ok_or(Error::Size)?)?;
    let mut data = sequence.to_le_bytes().to_vec();
    data.extend(payload);
    send(w, doc, kind, &data)
}
pub fn numbered(data: &[u8], expected: u32) -> Result<&[u8], Error> {
    let (seq, body) = data.split_first_chunk::<4>().ok_or(Error::Truncated)?;
    if u32::from_le_bytes(*seq) != expected {
        return Err(Error::Stale);
    }
    Ok(body)
}
pub fn receive_allowed(
    r: &mut impl Read,
    doc: Document,
    allowed: &[Kind],
) -> Result<(Kind, Vec<u8>), Error> {
    if field::<4>(r)? != *MAGIC {
        return Err(Error::Version);
    }
    let tag = field::<1>(r)?[0];
    let allowed = allowed
        .iter()
        .copied()
        .find(|&kind| kind as u8 == tag)
        .ok_or(Error::Permission)?;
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
    Ok((allowed, data))
}

pub fn storage_packet(scope: u8, action: u8, key: &str, value: &str) -> Result<Vec<u8>, Error> {
    if key.len() > 4096 || value.len() > 65536 {
        return Err(Error::Size);
    }
    let mut data = vec![scope, action];
    data.extend((key.len() as u16).to_le_bytes());
    data.extend(key.as_bytes());
    data.extend(value.as_bytes());
    storage_fields(&data)?;
    Ok(data)
}
pub fn storage_fields(data: &[u8]) -> Result<(u8, u8, &str, &str), Error> {
    let (&[scope, action, a, b], payload) =
        data.split_first_chunk::<4>().ok_or(Error::Truncated)?;
    if scope > 1 || action > 7 || (action >= 6 && (scope != 0 || u16::from_le_bytes([a, b]) != 0)) {
        return Err(Error::Permission);
    }
    let (k, v) = payload
        .split_at_checked(u16::from_le_bytes([a, b]) as usize)
        .ok_or(Error::Truncated)?;
    if k.len() > 4096 || v.len() > 65536 {
        return Err(Error::Size);
    }
    Ok((
        scope,
        action,
        std::str::from_utf8(k).map_err(|_| Error::Permission)?,
        std::str::from_utf8(v).map_err(|_| Error::Permission)?,
    ))
}

pub fn fetch_packet(code: u16, url: &str, body: &str) -> Result<Vec<u8>, Error> {
    if url.len() > 4096 || body.len() > 65536 {
        return Err(Error::Size);
    }
    let mut data = code.to_le_bytes().to_vec();
    data.extend((url.len() as u16).to_le_bytes());
    data.extend(url.as_bytes());
    data.extend(body.as_bytes());
    Ok(data)
}
pub fn fetch_fields(data: &[u8]) -> Result<(u16, &str, &str), Error> {
    let (&[a, b, c, d], data) = data.split_first_chunk::<4>().ok_or(Error::Truncated)?;
    let (url, body) = data
        .split_at_checked(u16::from_le_bytes([c, d]) as usize)
        .ok_or(Error::Truncated)?;
    if url.len() > 4096 || body.len() > 65536 {
        return Err(Error::Size);
    }
    Ok((
        u16::from_le_bytes([a, b]),
        std::str::from_utf8(url).map_err(|_| Error::Permission)?,
        std::str::from_utf8(body).map_err(|_| Error::Permission)?,
    ))
}
