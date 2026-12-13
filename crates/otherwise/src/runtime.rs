//! Document runtime owned exclusively by the sandboxed renderer thread.
use engine::dom::Document;
use ipc::{Document as Identity, Error, Kind, send};
use otherwise_script::Realm;
use std::{io, sync::mpsc::RecvTimeoutError, time::Instant};

enum Input {
    Viewport(f32),
    Fetch(Vec<u8>),
    WebAuthn(Vec<u8>),
}
enum Runtime {
    Static(Document),
    Script(Box<Realm>),
}
impl Runtime {
    fn start(
        document: Document,
        allow: bool,
        id: Identity,
        replies: std::sync::mpsc::Receiver<Vec<u8>>,
        storage: std::sync::mpsc::Receiver<Vec<u8>>,
    ) -> Result<Self, Error> {
        if !allow {
            return Ok(Self::Static(document));
        }
        let mut stack = vec![document.root()];
        let mut scripts = vec![];
        while let Some(node) = stack.pop() {
            if let Some(name) = document.name(node) {
                match &*name.local {
                    "meta"
                        if document.attr(node, "http-equiv").is_some_and(|v| {
                            v.trim().eq_ignore_ascii_case("content-security-policy")
                        }) =>
                    {
                        return Ok(Self::Static(document));
                    }
                    "script"
                        if document.attr(node, "src").is_none()
                            && matches!(
                                document.attr(node, "type").unwrap_or("").trim(),
                                "" | "text/javascript" | "application/javascript" | "module"
                            ) =>
                    {
                        scripts.push((
                            document
                                .attr(node, "type")
                                .is_some_and(|t| t.trim() == "module"),
                            document
                                .children(node)
                                .filter_map(|c| document.text(c))
                                .collect::<String>(),
                        ));
                        if scripts.len() > 64 {
                            // Script-heavy pages are shown as static text.
                            return Ok(Self::Static(document));
                        }
                    }
                    "template" | "noscript" => continue,
                    _ => {}
                }
            }
            let children = document.children(node).collect::<Vec<_>>();
            stack.extend(children.into_iter().rev());
        }
        if scripts.is_empty() {
            return Ok(Self::Static(document));
        }
        let sequence = std::cell::Cell::new(0u32);
        let mut realm = Realm::with_modules(move |path| {
            let next = sequence.get().checked_add(1)?;
            sequence.set(next);
            ipc::send_numbered(
                &mut io::stdout().lock(),
                id,
                Kind::ModuleRequest,
                next,
                path.as_bytes(),
            )
            .ok()?;
            let bytes = replies
                .recv_timeout(std::time::Duration::from_secs(6))
                .ok()?;
            std::str::from_utf8(ipc::numbered(&bytes, next).ok()?)
                .ok()
                .map(String::from)
        })
        .map_err(|_| Error::Size)?;
        let calls = std::cell::Cell::new(0u32);
        realm.attach(document).map_err(|_| Error::Size)?;
        realm
            .storage(move |scope, action, key, value| {
                let n = calls.get().checked_add(1).ok_or(())?;
                if n > 4096 {
                    return Err(());
                }
                let data = ipc::storage_packet(scope, action, key, value).map_err(|_| ())?;
                calls.set(n);
                ipc::send_numbered(&mut io::stdout().lock(), id, Kind::StorageRequest, n, &data)
                    .map_err(|_| ())?;
                let reply = storage
                    .recv_timeout(std::time::Duration::from_secs(3))
                    .map_err(|_| ())?;
                match ipc::numbered(&reply, n).map_err(|_| ())? {
                    [0] => Ok(None),
                    [1, bytes @ ..] => {
                        Ok(Some(std::str::from_utf8(bytes).map_err(|_| ())?.to_owned()))
                    }
                    _ => Err(()),
                }
            })
            .map_err(|_| Error::Permission)?;

        realm
            .install_fetch(move |sequence, url, post, mode| {
                let Ok(data) = ipc::fetch_packet(
                    mode | u16::from(post.is_some()),
                    url,
                    post.unwrap_or_default(),
                ) else {
                    return false;
                };
                ipc::send_numbered(
                    &mut io::stdout().lock(),
                    id,
                    Kind::FetchRequest,
                    sequence,
                    &data,
                )
                .is_ok()
            })
            .map_err(|_| Error::Size)?;
        realm
            .install_webauthn(move |sequence, req| {
                ipc::send_numbered(
                    &mut io::stdout().lock(),
                    id,
                    Kind::WebAuthnRequest,
                    sequence,
                    req.as_bytes(),
                )
                .is_ok()
            })
            .map_err(|_| Error::Size)?;
        scripts.sort_by_key(|(module, _)| *module);
        for (module, source) in scripts {
            // A script that throws must not take the page down, as in any browser.
            // A script stopped by a resource limit still fails the document.
            let result = if module {
                realm.module(&source).map(|_| ())
            } else {
                realm.eval(&source).map(|_| ())
            };
            if let Err(error) = result
                && otherwise_script::is_fatal(&error)
            {
                return Err(Error::Size);
            }
        }
        if let Err(error) = realm.eval("document.dispatchEvent(new Event('DOMContentLoaded'))")
            && otherwise_script::is_fatal(&error)
        {
            return Err(Error::Size);
        }
        realm.seal_modules();
        Ok(Self::Script(Box::new(realm)))
    }
    fn read<T>(&self, f: impl FnOnce(&Document) -> T) -> Result<T, Error> {
        match self {
            Self::Static(d) => Ok(f(d)),
            Self::Script(r) => Ok(f(&*r.document().ok_or(Error::Owner)?)),
        }
    }
    fn deadline(&self) -> Option<Instant> {
        match self {
            Self::Static(_) => None,
            Self::Script(r) => r.next_timer(),
        }
    }
}

pub fn run(id: Identity, source: &str, allow: bool, cosmetics: &str) -> Result<(), Error> {
    let mut doc = engine::parse(source).ok_or(Error::Size)?;
    doc.set_cosmetics(cosmetics);
    let (tx, rx) = std::sync::mpsc::sync_channel(5);
    let (responses, replies) = ipc::queue();
    let (storage_tx, storage_rx) = ipc::queue();
    std::thread::Builder::new()
        .name("renderer-input".into())
        .spawn(move || {
            let mut input = io::stdin().lock();
            while let Ok((kind, bytes)) = ipc::receive_allowed(
                &mut input,
                id,
                &[
                    Kind::Viewport,
                    Kind::ModuleSource,
                    Kind::StorageReply,
                    Kind::FetchReply,
                    Kind::WebAuthnReply,
                ],
            ) {
                match kind {
                    Kind::FetchReply => {
                        if tx.try_send(Input::Fetch(bytes)).is_err() {
                            break;
                        }
                    }
                    Kind::WebAuthnReply => {
                        if tx.try_send(Input::WebAuthn(bytes)).is_err() {
                            break;
                        }
                    }
                    Kind::Viewport => {
                        let Ok(raw) = bytes.try_into() else { break };
                        if tx
                            .try_send(Input::Viewport(f32::from_le_bytes(raw)))
                            .is_err()
                        {
                            break;
                        }
                    }
                    Kind::StorageReply => {
                        if storage_tx.try_send(bytes).is_err() {
                            break;
                        }
                    }
                    Kind::ModuleSource => {
                        if responses.try_send(bytes).is_err() {
                            break;
                        }
                    }
                    _ => break,
                }
            }
        })?;
    let mut runtime = Runtime::start(doc, allow, id, replies, storage_rx)?;
    send(&mut io::stdout().lock(), id, Kind::ModuleRequest, &[])?;
    let mut article = runtime.read(Document::article)?;
    if article.heading.is_empty() {
        article.heading = "Trang cục bộ".into();
    }
    if article.paragraphs.is_empty() {
        article.paragraphs.push(" ".into());
    }
    let mut payload = Vec::new();
    let mut body = article.paragraphs.join("\n\n");
    if body.len() > 180_000 {
        let mut end = 180_000;
        while !body.is_char_boundary(end) {
            end -= 1;
        }
        body.truncate(end);
    }
    let heading: String = article.heading.chars().take(300).collect();
    let links = article
        .links
        .into_iter()
        .filter(|l| l.len() <= 2048)
        .take(64);
    for field in [heading, body].into_iter().chain(links) {
        payload.extend((field.len() as u32).to_le_bytes());
        payload.extend(field.as_bytes());
    }
    send(&mut io::stdout().lock(), id, Kind::Article, &payload)?;
    let mut runs = 0;
    loop {
        let width = if let Some(at) = runtime.deadline() {
            match rx.recv_timeout(at.saturating_duration_since(Instant::now())) {
                Ok(w) => w,
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {
                    if let Runtime::Script(r) = &mut runtime
                        && r.tick(Instant::now()).map_err(|_| Error::Size)?
                    {
                        runs += 1;
                        if runs > 4096 {
                            return Err(Error::Size);
                        }
                    }
                    continue;
                }
            }
        } else if let Ok(w) = rx.recv() {
            w
        } else {
            break;
        };
        let width = match width {
            Input::Viewport(w) => w,
            Input::Fetch(data) => {
                let Runtime::Script(r) = &mut runtime else {
                    return Err(Error::Permission);
                };
                let (seq, data) = data.split_first_chunk::<4>().ok_or(Error::Truncated)?;
                let (status, url, body) = ipc::fetch_fields(data)?;
                r.complete_fetch(u32::from_le_bytes(*seq), status, url, body)
                    .map_err(|_| Error::Stale)?;
                continue;
            }
            Input::WebAuthn(data) => {
                let Runtime::Script(r) = &mut runtime else {
                    return Err(Error::Permission);
                };
                let (seq, rest) = data.split_first_chunk::<4>().ok_or(Error::Truncated)?;
                let (&flag, body) = rest.split_first().ok_or(Error::Truncated)?;
                if flag > 1 {
                    return Err(Error::Permission);
                }
                let payload = std::str::from_utf8(body).map_err(|_| Error::Permission)?;
                r.complete_webauthn(u32::from_le_bytes(*seq), flag == 1, payload)
                    .map_err(|_| Error::Stale)?;
                continue;
            }
        };
        let list = runtime
            .read(|doc| engine::paint::build(doc, width))?
            .ok_or(Error::Size)?;
        let timers = runtime.deadline().is_some()
            || matches!(&runtime, Runtime::Script(r) if r.fetching() || r.webauthn_pending());
        let media = matches!(&runtime, Runtime::Script(r) if r.media_active());
        let mut list = list;
        let mut encoded = crate::frame::encode(&list);
        while encoded.len() > 200_000 && !list.commands.is_empty() {
            list.commands.truncate(list.commands.len() * 3 / 4);
            encoded = crate::frame::encode(&list);
        }
        let mut bytes = vec![u8::from(timers) | (u8::from(media) << 1)];
        bytes.extend(encoded);
        send(&mut io::stdout().lock(), id, Kind::Frame, &bytes)?;
    }
    Ok(())
}
