//! Document runtime owned exclusively by the sandboxed renderer thread.
use engine::dom::Document;
use ipc::{Document as Identity, Error, Kind, send};
use otherwise_script::Realm;
use std::{io, sync::mpsc::RecvTimeoutError, time::Instant};

enum Input {
    Viewport(f32),
    Activate(f32,u32),
    Fetch(Vec<u8>),
    WebAuthn(Vec<u8>),
}
enum Runtime {
    Static(Document),
    Script(Box<Realm>),
}
impl Runtime {
    fn start(
        mut document: Document,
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
        let mut sheets = vec![];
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
                    "template" | "noscript" => continue,
                    "script" | "link" if document.attr(node, "integrity").is_some() => continue,
                    "link"
                        if document
                            .attr(node, "rel")
                            .is_some_and(|v| v.trim().eq_ignore_ascii_case("stylesheet"))
                            && document.attr(node, "disabled").is_none()
                            && matches!(
                                document.attr(node, "media").unwrap_or("").trim(),
                                "" | "screen" | "all"
                            ) =>
                    {
                        if let Some(path) = document.attr(node, "href")
                            && sheets.len() < 16
                        {
                            sheets.push((node, path.to_owned()));
                        }
                    }
                    "script" => {
                        let ty = document
                            .attr(node, "type")
                            .unwrap_or("")
                            .trim()
                            .to_ascii_lowercase();
                        if matches!(
                            ty.as_str(),
                            "" | "text/javascript" | "application/javascript" | "module"
                        ) && scripts.len() < 64
                        {
                            let src = document.attr(node, "src").map(str::to_owned);
                            let module = ty == "module";
                            let deferred =
                                module || (src.is_some() && document.attr(node, "defer").is_some());
                            scripts.push((deferred, module, node, src));
                        }
                    }
                    _ => {}
                }
            }
            let children = document.children(node).collect::<Vec<_>>();
            stack.extend(children.into_iter().rev());
        }
        // Share a monotonic sequence and the broker's request budget with ES imports.
        let sequence = std::cell::Cell::new(0u32);
        let request = std::rc::Rc::new(move |kind: u8, path: &str| -> Option<String> {
            if path.len() > 2048 || path.trim().is_empty() || sequence.get() >= 16 {
                return None;
            }
            let next = sequence.get() + 1;
            sequence.set(next);
            let mut data = vec![kind];
            data.extend_from_slice(path.as_bytes());
            ipc::send_numbered(
                &mut io::stdout().lock(),
                id,
                Kind::ModuleRequest,
                next,
                &data,
            )
            .ok()?;
            let bytes = replies
                .recv_timeout(std::time::Duration::from_secs(6))
                .ok()?;
            std::str::from_utf8(ipc::numbered(&bytes, next).ok()?)
                .ok()
                .map(String::from)
        });
        for (node, path) in sheets {
            if let Some(css) = request(2, &path) {
                document.set_sheet(node, css);
            }
        }
        if scripts.is_empty() {
            return Ok(Self::Static(document));
        }
        scripts.sort_by_key(|s| s.0);
        let scripts = scripts
            .into_iter()
            .map(|(_, module, node, src)| {
                let inline = if src.is_none() {
                    document
                        .children(node)
                        .filter_map(|c| document.text(c))
                        .collect::<String>()
                } else {
                    String::new()
                };
                (module, src, inline)
            })
            .collect::<Vec<_>>();
        let imports = request.clone();
        let mut realm =
            Realm::with_modules(move |path| imports(0, path)).map_err(|_| Error::Size)?;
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
        for (module, src, inline) in scripts {
            let source = match src {
                Some(path) => match request(1, &path) {
                    Some(text) if !text.is_empty() => text,
                    _ => continue,
                },
                None => inline,
            };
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
                    Kind::Activate,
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
                    Kind::Activate => {
                        let Some((w,id))=bytes.split_first_chunk::<4>() else {break;};
                        let Ok(id)=id.try_into() else {break;};
                        if tx.try_send(Input::Activate(f32::from_le_bytes(*w),u32::from_le_bytes(id))).is_err(){break;}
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
    let mut article = runtime.read(|doc| {
        let mut article = doc.article();
        if article.heading.is_empty()
            && let Some(title) = doc.find("title")
        {
            article.heading = doc
                .children(title)
                .filter_map(|n| doc.text(n))
                .collect::<String>()
                .trim()
                .to_owned();
        }
        if article.paragraphs.is_empty() && !article.heading.is_empty() {
            let mut stack = vec![doc.root()];
            while let Some(node) = stack.pop() {
                if doc.name(node).is_some_and(|n| &*n.local == "meta")
                    && doc
                        .attr(node, "name")
                        .is_some_and(|n| n.eq_ignore_ascii_case("description"))
                    && let Some(desc) = doc.attr(node, "content")
                {
                    article.paragraphs.push(desc.chars().take(600).collect());
                    break;
                }
                stack.extend(doc.children(node));
            }
        }
        article
    })?;
    if article.heading.is_empty() {
        article.heading = "Trang web".into();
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
        if payload.len() + 4 + field.len() > 262144 {
            break;
        }
        payload.extend((field.len() as u32).to_le_bytes());
        payload.extend(field.as_bytes());
    }
    send(&mut io::stdout().lock(), id, Kind::Article, &payload)?;
    let mut runs = 0;
    let mut controls=std::collections::HashMap::<engine::dom::Handle,u32>::new();
    let mut next_action=0u32;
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
        let mut navigation=String::new();
        let width = match width {
            Input::Activate(w,id)=>{
                if let Some((&node,_))=controls.iter().find(|&(_,token)|*token==id) {
                    let allowed=match &mut runtime {
                        Runtime::Static(_)=>true,
                        Runtime::Script(r)=>match r.click(node) {
                            Ok(ok)=>ok,
                            Err(e) if otherwise_script::is_fatal(&e)=>return Err(Error::Size),
                            Err(_)=>false,
                        }
                    };
                    if allowed {
                        navigation=runtime.read(|doc|{
                            doc.name(node).filter(|n| &*n.local=="a").and_then(|_|doc.attr(node,"href")).filter(|href|href.len()<=4096).unwrap_or_default().to_owned()
                        })?;
                    }
                }
                w
            }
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
        let mut current=std::collections::HashMap::new();
        let list=runtime.read(|doc|engine::paint::build_interactive(doc,width,|node|{
            *current.entry(node).or_insert_with(|| controls.get(&node).copied().unwrap_or_else(||{
                next_action=next_action.saturating_add(1);
                next_action
            }))
        }))?.ok_or(Error::Size)?;
        controls=current;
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
        bytes.extend((navigation.len() as u16).to_le_bytes());
        bytes.extend(navigation.as_bytes());
        bytes.extend(encoded);
        send(&mut io::stdout().lock(), id, Kind::Frame, &bytes)?;
    }
    Ok(())
}
