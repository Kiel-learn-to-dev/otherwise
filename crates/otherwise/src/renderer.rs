#![forbid(unsafe_code)]
use crate::authority::Authority;
use ipc::{Document, Error, Kind, receive, send};
use std::{
    io::{self, PipeWriter},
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
    let allow = match receive(&mut input, doc, Kind::ScriptPolicy)?.as_slice() {
        [0] => false,
        [1] => true,
        _ => return Err(Error::Permission),
    };
    let cosmetics = receive(&mut input, doc, Kind::Cosmetics)?;
    let source = receive(&mut input, doc, Kind::Parse)?;
    drop(input);
    drop(output);
    let source = std::str::from_utf8(&source)
        .map_err(|_| Error::Size)?
        .to_owned();
    let cosmetics = std::str::from_utf8(&cosmetics)
        .map_err(|_| Error::Size)?
        .to_owned();
    std::thread::Builder::new()
        .name("renderer-worker".into())
        .stack_size(8 * 1024 * 1024)
        .spawn(move || crate::runtime::run(doc, &source, allow, &cosmetics))?
        .join()
        .map_err(|_| Error::Size)?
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

type Pipes = (
    std::sync::Arc<std::sync::Mutex<PipeWriter>>,
    Receiver<Vec<u8>>,
    std::sync::Arc<std::sync::atomic::AtomicBool>,
);

fn storage_reply(
    access: Option<&Authority>,
    doc: Document,
    sequence: &mut u32,
    bytes: &[u8],
) -> Result<Vec<u8>, Error> {
    if *sequence >= 4096 {
        return Err(Error::Size);
    }
    *sequence += 1;
    let (scope, action, key, value) = ipc::storage_fields(ipc::numbered(bytes, *sequence)?)?;
    let mut store = crate::storage::STORE
        .lock()
        .map_err(|_| Error::Permission)?;
    let origin = access.ok_or(Error::Permission)?.origin(doc)?;
    let result = if action >= 6 {
        drop(store);
        let base = access.ok_or(Error::Permission)?.base(doc)?;
        BROKER
            .get()
            .ok_or(Error::Permission)?
            .script_cookie(base, (action == 7).then_some(value))
            .map_err(|_| Error::Permission)
    } else {
        store.apply(origin, doc.tab, scope, action, key, value)
    };
    match result {
        Ok(None) => Ok(vec![0]),
        Ok(Some(s)) => {
            let mut data = vec![1];
            data.extend(s.as_bytes());
            Ok(data)
        }
        Err(Error::Size) => Ok(vec![2]),
        Err(err) => Err(err),
    }
}

struct FrameReply {
    list:engine::paint::List,
    timers:bool,
    media:bool,
    href:Option<String>,
}
type LayoutResult = (Pipes, Option<FrameReply>);
// Windows creates and deletes AppContainer profiles synchronously. Keep both operations
// off the window thread, including cancellation while a launch is still queued.
type Job = Box<dyn FnOnce() + Send>;
fn lifecycle() -> &'static std::sync::mpsc::Sender<Job> {
    static QUEUE: std::sync::OnceLock<std::sync::mpsc::Sender<Job>> = std::sync::OnceLock::new();
    QUEUE.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<Job>();
        std::thread::Builder::new().name("sandbox-lifecycle".into()).spawn(move || {
            for job in rx {job();}
        }).expect("sandbox lifecycle worker");
        tx
    })
}

pub fn finish_cleanup() {
    let (tx,rx)=ipc::queue();
    if lifecycle().send(Box::new(move || {let _=tx.send(());})).is_ok() {
        let _=rx.recv();
    }
}

pub(crate) struct Launch {
    result: Receiver<io::Result<Renderer>>,
    active: std::sync::Arc<std::sync::atomic::AtomicBool>,
}
impl Drop for Launch {
    fn drop(&mut self) {
        self.active.store(false,std::sync::atomic::Ordering::Release);
    }
}
impl Launch {
    pub fn start(exe:&Path,doc:Document,address:Option<String>,auth:Option<std::sync::Arc<dyn crate::webauthn::Authenticator>>) -> Self {
        let exe=exe.to_owned();
        let (tx,result)=ipc::queue();
        let active=std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
        let live=active.clone();
        let _=lifecycle().send(Box::new(move || {
            if !live.load(std::sync::atomic::Ordering::Acquire) {return;}
            let result=Renderer::open_if_active(&exe,doc,address,auth,live);
            let _=tx.send(result);
        }));
        Self{result,active}
    }
    pub fn poll(&mut self)->Option<io::Result<Renderer>> {
        match self.result.try_recv() {
            Ok(result)=>{
                // Transfer cancellation ownership to the renderer.
                self.active=std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
                Some(result)
            }
            Err(TryRecvError::Empty)=>None,
            Err(_)=>Some(Err(io::ErrorKind::BrokenPipe.into())),
        }
    }
}

pub struct Renderer {
    layout: Option<Receiver<LayoutResult>>,
    pipes: Option<Pipes>,
    child: Option<winsandbox::Process>,
    doc: Document,
    deadline: Instant,
    result: Receiver<(Option<State>, Pipes, Option<String>)>,
    pub address: Option<String>,

    active: std::sync::Arc<std::sync::atomic::AtomicBool>,
    cancel: std::sync::Arc<crate::webauthn::Cancellation>,
    ready: bool,
    pub timers: bool,
    pub(crate) click:Option<u32>,
    pub(crate) href:Option<String>,
    pub media_active: bool,
}
impl Renderer {
    pub fn launch(exe: &Path, doc: Document) -> io::Result<Self> {
        Self::open(exe, doc, None)
    }
    pub fn open(exe: &Path, doc: Document, address: Option<String>) -> io::Result<Self> {
        Self::open_with_authenticator(exe, doc, address, None)
    }
    pub fn open_with_authenticator(
        exe: &Path,
        doc: Document,
        address: Option<String>,
        authenticator: Option<std::sync::Arc<dyn crate::webauthn::Authenticator>>,
    ) -> io::Result<Self> {
        Self::open_if_active(exe,doc,address,authenticator,std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true)))
    }
    fn open_if_active(exe:&Path,doc:Document,address:Option<String>,authenticator:Option<std::sync::Arc<dyn crate::webauthn::Authenticator>>,active:std::sync::Arc<std::sync::atomic::AtomicBool>)->io::Result<Self>{
        let args = format!("--renderer {} {} {}", doc.tab, doc.id, doc.generation);
        let child = winsandbox::launch(exe, &args)?;
        let (tx, result) = ipc::queue();
        if !active.load(std::sync::atomic::Ordering::Acquire) {return Err(io::ErrorKind::Interrupted.into());}
        let cancel = std::sync::Arc::new(crate::webauthn::Cancellation::new());
        let auth = authenticator.unwrap_or_else(|| {
            AUTHENTICATOR
                .get_or_init(crate::webauthn::default_authenticator)
                .clone()
        });
        let mut renderer = Self {
            layout: None,
            pipes: None,
            active: active.clone(),
            cancel: cancel.clone(),
            address: None,

            doc,
            deadline: Instant::now() + Duration::from_secs(if address.is_some() { 32 } else { 5 }),
            result,
            ready: false,
            timers: false,
            click:None,href:None,
            media_active: false,
            child:Some(child),
        };
        let mut input = renderer
            .child.as_mut().unwrap()
            .stdin
            .take()
            .ok_or(io::ErrorKind::BrokenPipe)?;
        let mut output = renderer
            .child.as_mut().unwrap()
            .stdout
            .take()
            .ok_or(io::ErrorKind::BrokenPipe)?;
        std::thread::Builder::new()
            .name("document-ipc".into())
            .spawn(move || {
                let mut authority = None;
                let mut sequence = 0;
                let mut allow = false;
                let mut connect = otherwise_net::Connect::Deny;
                let mut exchange = || -> Result<State, Error> {
                    send(&mut input, doc, Kind::Hello, &[])?;
                    receive(&mut output, doc, Kind::Ready)?;

                    let mut cosmetics = String::new();

                    let html = if let Some(url) = address.as_deref() {
                        let broker = BROKER.get_or_init(default_broker);
                        match broker
                            .get_while(url, || active.load(std::sync::atomic::Ordering::Acquire))
                        {
                            Ok(page) => {
                                allow = page.allow_scripts;
                                connect = page.connect;
                                cosmetics = page.cosmetics;
                                authority =
                                    Some(Authority::new(doc, &page.address, active.clone())?);
                                page.html
                            }
                            Err(err) => return Ok(State::Network(err)),
                        }
                    } else {
                        super::RIVER.to_owned()
                    };
                    send(&mut input, doc, Kind::ScriptPolicy, &[u8::from(allow)])?;
                    send(&mut input, doc, Kind::Cosmetics, cosmetics.as_bytes())?;
                    send(&mut input, doc, Kind::Parse, html.as_bytes())?;
                    for i in 0..=16 {
                        let request = loop {
                            let (kind, bytes) = ipc::receive_allowed(
                                &mut output,
                                doc,
                                &[Kind::ModuleRequest, Kind::StorageRequest],
                            )?;
                            if kind == Kind::ModuleRequest {
                                break bytes;
                            }
                            if !allow {
                                return Err(Error::Permission);
                            }
                            let reply =
                                storage_reply(authority.as_ref(), doc, &mut sequence, &bytes)?;
                            ipc::send_numbered(
                                &mut input,
                                doc,
                                Kind::StorageReply,
                                sequence,
                                &reply,
                            )?;
                        };
                        if request.is_empty() {
                            return decode(&receive(&mut output, doc, Kind::Article)?)
                                .ok_or(Error::Size);
                        }
                        if !allow || i == 16 {
                            return Err(Error::Permission);
                        }
                        let access = authority.as_ref().ok_or(Error::Permission)?;
                        let base = access.base(doc)?;
                        let (&kind, path) = ipc::numbered(&request, i + 1)?
                            .split_first()
                            .ok_or(Error::Size)?;
                        let path = std::str::from_utf8(path).map_err(|_| Error::Permission)?;
                        let broker = BROKER.get().ok_or(Error::Permission)?;
                        let current = || active.load(std::sync::atomic::Ordering::Acquire);
                        let source = match kind {
                            0 => broker
                                .module(base, path, current)
                                .map_err(|_| Error::Permission)?,
                            // Missing or blocked scripts and sheets must not abort the document.
                            1 | 2 => broker
                                .subresource(base, path, kind == 2, current)
                                .unwrap_or_default(),
                            _ => return Err(Error::Permission),
                        };
                        access.origin(doc)?;
                        ipc::send_numbered(
                            &mut input,
                            doc,
                            Kind::ModuleSource,
                            i + 1,
                            source.as_bytes(),
                        )?;
                    }
                    Err(Error::Size)
                };

                let response = exchange().ok();
                let (frames, rx) = ipc::queue();
                let pending = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
                let writer = std::sync::Arc::new(std::sync::Mutex::new(input));
                let ready = matches!(response, Some(State::Ready(..)));
                let address = authority
                    .as_ref()
                    .and_then(|a| a.base(doc).ok())
                    .map(str::to_owned);
                if tx
                    .try_send((response, (writer.clone(), rx, pending.clone()), address))
                    .is_err()
                    || !ready
                {
                    return;
                }
                let mut fetches = None;
                let mut serial = 0u32;
                let mut webauthn_seq = 0u32;
                let webauthn_busy = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
                while let Ok((kind, bytes)) = ipc::receive_allowed(
                    &mut output,
                    doc,
                    &[
                        Kind::Frame,
                        Kind::StorageRequest,
                        Kind::FetchRequest,
                        Kind::WebAuthnRequest,
                    ],
                ) {
                    if kind == Kind::WebAuthnRequest {
                        if !allow || webauthn_seq >= 16 {
                            break;
                        }
                        if webauthn_busy.swap(true, std::sync::atomic::Ordering::AcqRel) {
                            break;
                        }
                        let Some(access) = authority.as_ref() else {
                            break;
                        };
                        let Ok(origin) = access.origin(doc).map(str::to_owned) else {
                            break;
                        };
                        webauthn_seq += 1;
                        let seq = webauthn_seq;
                        let Ok(req_bytes) = ipc::numbered(&bytes, seq) else {
                            break;
                        };
                        let Ok(req_json) = std::str::from_utf8(req_bytes).map(str::to_owned) else {
                            break;
                        };
                        let writer = writer.clone();
                        let active = active.clone();
                        let cancel = cancel.clone();
                        let auth = auth.clone();
                        let busy = webauthn_busy.clone();
                        if std::thread::Builder::new()
                            .name("document-webauthn".into())
                            .spawn(move || {
                                let (ok, payload) =
                                    crate::webauthn::execute(&*auth, &origin, &req_json, &cancel);
                                busy.store(false, std::sync::atomic::Ordering::Release);
                                if !active.load(std::sync::atomic::Ordering::Acquire)
                                    || cancel.is_cancelled()
                                {
                                    return;
                                }
                                let mut out = Vec::with_capacity(1 + payload.len());
                                out.push(u8::from(ok));
                                out.extend_from_slice(payload.as_bytes());
                                if let Ok(mut w) = writer.lock() {
                                    let _ = ipc::send_numbered(
                                        &mut *w,
                                        doc,
                                        Kind::WebAuthnReply,
                                        seq,
                                        &out,
                                    );
                                }
                            })
                            .is_err()
                        {
                            break;
                        }
                    } else if kind == Kind::FetchRequest {
                        if !allow || serial >= 128 {
                            break;
                        }
                        let Some(access) = authority.as_ref() else {
                            break;
                        };
                        let Ok(base) = access.base(doc) else { break };
                        serial += 1;
                        let Ok(data) = ipc::numbered(&bytes, serial) else {
                            break;
                        };
                        let Ok((_, path, _)) = ipc::fetch_fields(data) else {
                            break;
                        };
                        if !connect.permits(base, path) {
                            let Ok(mut output) = writer.lock() else { break };
                            if ipc::send_numbered(
                                &mut *output,
                                doc,
                                Kind::FetchReply,
                                serial,
                                &[0; 4],
                            )
                            .is_err()
                            {
                                break;
                            }
                            continue;
                        }
                        if fetches.is_none() {
                            fetches = start_fetch_worker(
                                doc,
                                base.to_owned(),
                                writer.clone(),
                                active.clone(),
                            )
                            .ok();
                        }
                        let Some(queue) = &fetches else { break };
                        if queue.try_send((serial, data.to_vec())).is_err() {
                            break;
                        }
                    } else if kind == Kind::Frame {
                        if !pending.swap(false, std::sync::atomic::Ordering::AcqRel)
                            || frames.try_send(bytes).is_err()
                        {
                            break;
                        }
                    } else {
                        if !allow {
                            break;
                        }
                        let Ok(reply) =
                            storage_reply(authority.as_ref(), doc, &mut sequence, &bytes)
                        else {
                            break;
                        };
                        let Ok(mut input) = writer.lock() else { break };
                        if ipc::send_numbered(
                            &mut *input,
                            doc,
                            Kind::StorageReply,
                            sequence,
                            &reply,
                        )
                        .is_err()
                        {
                            break;
                        }
                    }
                }
            })?;
        Ok(renderer)
    }
    pub fn needs_frame(&self)->bool{
        self.timers || self.layout.is_some() || self.click.is_some()
    }
    pub fn layout(&mut self, width: f32) -> io::Result<Option<engine::paint::List>> {
        if let Some(rx) = &self.layout {
            match rx.try_recv() {
                Ok((pipes, frame)) => {
                    self.pipes = Some(pipes);
                    self.layout = None;
                    let reply=frame.ok_or(io::ErrorKind::InvalidData)?;
                    self.timers=reply.timers;
                    self.media_active=reply.media;
                    self.href=reply.href;
                    if reply.list.width==width || self.href.is_some() {
                        return Ok(Some(reply.list));
                    }
                }
                Err(TryRecvError::Empty) if Instant::now() < self.deadline => return Ok(None),
                _ => return Err(io::ErrorKind::BrokenPipe.into()),
            }
        }
        let Some((input, output, pending)) = self.pipes.take() else {
            return Ok(None);
        };
        let doc = self.doc;
        let click=self.click.take();
        let (tx, rx) = ipc::queue();
        std::thread::Builder::new()
            .name("layout-ipc".into())
            .spawn(move || {
                let frame = input
                    .lock()
                    .ok()
                    .and_then(|mut writer| {
                        pending.store(true, std::sync::atomic::Ordering::Release);
                        if let Some(id)=click {
                            let data=[width.to_le_bytes(),id.to_le_bytes()].concat();
                            send(&mut *writer,doc,Kind::Activate,&data).ok()
                        } else {
                            send(&mut *writer, doc, Kind::Viewport, &width.to_le_bytes()).ok()
                        }
                    })
                    .and_then(|_| output.recv_timeout(Duration::from_secs(5)).ok())
                    .and_then(|bytes| {
                        let (&flag, body) = bytes.split_first()?;
                        if flag > 3 {
                            return None;
                        }
                        let (len,body)=body.split_first_chunk::<2>()?;
                        let length=u16::from_le_bytes(*len) as usize;
                        if length>4096 || (length>0 && click.is_none()) {return None;}
                        let (href,data)=body.split_at_checked(length)?;
                        let href=std::str::from_utf8(href).ok()?;
                        Some(FrameReply{
                            list:crate::frame::decode(data,width)?,
                            timers:flag & 1 != 0,
                            media:flag & 2 != 0,
                            href:(!href.is_empty()).then(|| href.to_owned()),
                        })
                    });
                let _ = tx.try_send(((input, output, pending), frame));
            })?;
        self.deadline = Instant::now() + Duration::from_secs(5);
        self.layout = Some(rx);
        Ok(None)
    }
    pub fn exited(&mut self) -> bool {
        self.child.as_ref().is_none_or(|child| !matches!(child.wait(Duration::ZERO), Ok(None)))
    }
    pub fn stop(&mut self) {
        self.active
            .store(false, std::sync::atomic::Ordering::Release);
        self.cancel.cancel();
        if let Some(child)=self.child.take() {
            let _=lifecycle().send(Box::new(move ||drop(child)));
        }
    }
    pub fn poll(&mut self, current: Document) -> State {
        if current != self.doc {
            self.stop();
            return State::Discarded;
        }
        if self.child.is_none() {return State::Failed;}
        if self.ready {
            return if self.exited(){State::Failed}else{State::Unchanged};
        }
        match self.result.try_recv() {
            Ok((Some(article), input, address)) => {
                self.address = address;
                self.pipes = Some(input);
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

type FetchQueue = std::sync::mpsc::SyncSender<(u32, Vec<u8>)>;
fn start_fetch_worker(
    doc: Document,
    base: String,
    writer: std::sync::Arc<std::sync::Mutex<PipeWriter>>,
    active: std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> io::Result<FetchQueue> {
    let (tx, rx) = std::sync::mpsc::sync_channel::<(u32, Vec<u8>)>(4);
    std::thread::Builder::new()
        .name("document-fetch".into())
        .spawn(move || {
            let live = || active.load(std::sync::atomic::Ordering::Acquire);
            while let Ok((seq, data)) = rx.recv() {
                if !live() {
                    break;
                }
                let Ok((code, url, body)) = ipc::fetch_fields(&data) else {
                    break;
                };
                let credentials = match code & !1 {
                    0 => otherwise_net::Credentials::SameOrigin,
                    2 => otherwise_net::Credentials::Omit,
                    4 => otherwise_net::Credentials::Include,
                    _ => break,
                };
                let post = match code & 1 {
                    0 if body.is_empty() => None,
                    1 => Some(body),
                    _ => break,
                };
                let Some(broker) = BROKER.get() else { break };
                let reply = broker
                    .cors(&base, url, post, credentials, live)
                    .ok()
                    .and_then(|r| ipc::fetch_packet(r.status, &r.url, &r.body).ok())
                    .unwrap_or_else(|| vec![0; 4]);
                if !live() {
                    break;
                }
                let Ok(mut output) = writer.lock() else { break };
                if ipc::send_numbered(&mut *output, doc, Kind::FetchReply, seq, &reply).is_err() {
                    break;
                }
            }
        })?;
    Ok(tx)
}

pub(crate) static BROKER: std::sync::OnceLock<otherwise_net::Broker> = std::sync::OnceLock::new();
static AUTHENTICATOR: std::sync::OnceLock<std::sync::Arc<dyn crate::webauthn::Authenticator>> =
    std::sync::OnceLock::new();
/// Install the embedding application's broker before the first navigation.
pub fn install_broker(broker: otherwise_net::Broker) -> bool {
    BROKER.set(broker).is_ok()
}
pub fn install_authenticator(auth: std::sync::Arc<dyn crate::webauthn::Authenticator>) -> bool {
    AUTHENTICATOR.set(auth).is_ok()
}
pub fn exception(address: &str) -> Option<bool> {
    otherwise_net::local_address(address)?;
    Some(BROKER.get()?.exempt(address))
}
pub fn toggle_exception(address: &str) {
    if let Some(broker) = BROKER.get()
        && otherwise_net::local_address(address).is_some()
    {
        broker.toggle_exception(address);
    }
}
fn default_broker() -> otherwise_net::Broker {
    configure_filters(otherwise_net::Broker::new())
}
pub(crate) fn configure_filters(broker: otherwise_net::Broker) -> otherwise_net::Broker {
    // Development builds use the workspace beside target. Packaged builds
    // look beside the executable and never load lists from the working directory.
    let dir = std::env::current_exe().ok().and_then(|exe| {
        let base = exe
            .ancestors()
            .take(10)
            .find(|p| p.file_name().is_some_and(|n| n == "target"))
            .and_then(|p| p.parent())
            .or_else(|| exe.parent())?;
        Some(base.join("filters-local"))
    });
    match dir {
        Some(path) => {
            let broker = broker.with_filter_directory(path.clone());
            if broker.refresh(&path).is_err() {
                eprintln!("Only built-in local rules active.");
            }
            broker
        }
        None => broker,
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
