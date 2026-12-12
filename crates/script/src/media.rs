use boa_engine::{
    Context, JsError, JsNativeError, JsObject, JsResult, JsString, JsValue, NativeFunction,
    js_string,
    object::builtins::{JsArray, JsUint8Array},
};
use media::{MediaError, MediaSource, PlaybackSession, ReadyState, TimeRanges};
use std::{cell::RefCell, collections::HashMap, time::Instant};

const MAX_SOURCES: usize = 8;
const MAX_SESSIONS: usize = 8;
const MAX_URLS: usize = 16;

struct MediaStore {
    next_id: u32,
    sources: HashMap<u32, MediaSource>,
    attached: HashMap<u32, u32>,
    sessions: HashMap<u32, PlaybackSession>,
    urls: HashMap<String, u32>,
    last_tick: Instant,
    installer: Option<JsObject>,
}

impl MediaStore {
    fn new() -> Self {
        Self {
            next_id: 1,
            sources: HashMap::new(),
            attached: HashMap::new(),
            sessions: HashMap::new(),
            urls: HashMap::new(),
            last_tick: Instant::now(),
            installer: None,
        }
    }

    fn alloc_id(&mut self) -> JsResult<u32> {
        let id = self.next_id;
        self.next_id = self
            .next_id
            .checked_add(1)
            .ok_or_else(|| media_err("Media ID overflow"))?;
        Ok(id)
    }

    fn source(&self, ms_id: u32) -> JsResult<&MediaSource> {
        if let Some(sid) = self.attached.get(&ms_id) {
            self.sessions
                .get(sid)
                .map(|s| &s.source)
                .ok_or_else(|| media_err("Unknown MediaSource"))
        } else {
            self.sources
                .get(&ms_id)
                .ok_or_else(|| media_err("Unknown MediaSource"))
        }
    }

    fn source_mut(&mut self, ms_id: u32) -> JsResult<&mut MediaSource> {
        if let Some(&sid) = self.attached.get(&ms_id) {
            self.sessions
                .get_mut(&sid)
                .map(|s| &mut s.source)
                .ok_or_else(|| media_err("Unknown MediaSource"))
        } else {
            self.sources
                .get_mut(&ms_id)
                .ok_or_else(|| media_err("Unknown MediaSource"))
        }
    }

    fn any_active(&self) -> bool {
        self.sessions.values().any(PlaybackSession::is_active)
    }
}

type BuiltinFn = fn(&JsValue, &[JsValue], &mut Context) -> JsResult<JsValue>;

pub(crate) fn install(cx: &mut Context) -> JsResult<()> {
    cx.insert_data(RefCell::new(MediaStore::new()));
    let builtins: [(&str, usize, BuiltinFn); 19] = [
        ("__media_new_source", 0, new_source),
        ("__media_add_sb", 2, add_sb),
        ("__media_state", 1, source_state),
        ("__media_set_duration", 2, set_duration),
        ("__media_end", 1, end_source),
        ("__media_sb_buffered", 2, sb_buffered),
        ("__media_sb_append", 5, sb_append),
        ("__media_sb_remove", 4, sb_remove),
        ("__media_sb_abort", 2, sb_abort),
        ("__media_create_url", 1, create_url),
        ("__media_revoke_url", 1, revoke_url),
        ("__media_ensure_session", 0, ensure_session),
        ("__media_attach_url", 2, attach_url),
        ("__media_session_state", 1, session_state),
        ("__media_session_buffered", 1, session_buffered),
        ("__media_seek", 2, session_seek),
        ("__media_play", 2, session_play),
        ("__media_set_audio", 3, session_audio),
        ("__media_set_hidden", 2, session_hidden),
    ];
    for (name, len, func) in builtins {
        cx.register_global_builtin_callable(
            js_string!(name),
            len,
            NativeFunction::from_fn_ptr(func),
        )?;
    }
    let installer = cx
        .eval(boa_engine::Source::from_bytes(include_str!("media.js")))?
        .as_callable();
    cx.run_jobs()?;
    if let Some(store) = cx.get_data::<RefCell<MediaStore>>() {
        store.borrow_mut().installer = installer;
    }
    Ok(())
}

pub(crate) fn attach_elements(cx: &mut Context) -> JsResult<()> {
    let installer = cx
        .get_data::<RefCell<MediaStore>>()
        .and_then(|s| s.borrow().installer.clone());
    let Some(installer) = installer else {
        return Ok(());
    };
    let elem = cx.global_object().get(js_string!("Element"), cx)?;
    let Some(elem_obj) = elem.as_object() else {
        return Ok(());
    };
    let proto = elem_obj.get(js_string!("prototype"), cx)?;
    installer.call(&JsValue::undefined(), &[proto], cx)?;
    Ok(())
}

pub(crate) fn any_active(cx: &Context) -> bool {
    cx.get_data::<RefCell<MediaStore>>()
        .is_some_and(|s| s.borrow().any_active())
}

pub(crate) fn advance_all(cx: &Context, now: Instant) {
    let Some(store) = cx.get_data::<RefCell<MediaStore>>() else {
        return;
    };
    let mut store = store.borrow_mut();
    let elapsed_ms = now
        .saturating_duration_since(store.last_tick)
        .as_millis()
        .min(u64::MAX as u128) as u64;
    store.last_tick = now;
    if elapsed_ms == 0 {
        return;
    }
    for session in store.sessions.values_mut() {
        session.advance(elapsed_ms);
    }
}

fn media_err(msg: &'static str) -> JsError {
    JsNativeError::typ().with_message(msg).into()
}

fn map_media_err(err: MediaError) -> JsError {
    let msg = match err {
        MediaError::QuotaExceeded => "QuotaExceededError: SourceBuffer quota exceeded",
        MediaError::InvalidBox => "InvalidBox: malformed media segment",
        MediaError::InvalidMime => "InvalidMime: invalid media MIME type",
        MediaError::InvalidState => "InvalidStateError: invalid MediaSource state",
        MediaError::InvalidRange => "InvalidRange: invalid buffered range",
        MediaError::NotSupported => "NotSupportedError: unsupported media type",
        MediaError::LimitExceeded => "LimitExceeded: media buffer limit reached",
    };
    JsNativeError::typ().with_message(msg).into()
}

fn store(cx: &Context) -> JsResult<&RefCell<MediaStore>> {
    cx.get_data::<RefCell<MediaStore>>()
        .ok_or_else(|| media_err("Media store unavailable"))
}

fn arg_u32(args: &[JsValue], idx: usize) -> JsResult<u32> {
    args.get(idx)
        .and_then(JsValue::as_number)
        .filter(|n| n.is_finite() && *n >= 0.0 && *n <= f64::from(u32::MAX))
        .map(|n| n as u32)
        .ok_or_else(|| media_err("Expected u32"))
}

fn arg_u64(args: &[JsValue], idx: usize) -> JsResult<u64> {
    args.get(idx)
        .and_then(JsValue::as_number)
        .filter(|n| n.is_finite() && *n >= 0.0)
        .map(|n| n as u64)
        .ok_or_else(|| media_err("Expected u64"))
}

fn arg_str(args: &[JsValue], idx: usize) -> JsResult<String> {
    args.get(idx)
        .and_then(JsValue::as_string)
        .filter(|s| s.len() <= 512)
        .map(|s| s.to_std_string_lossy())
        .ok_or_else(|| media_err("Expected string"))
}

fn ranges_to_js(ranges: &TimeRanges, cx: &mut Context) -> JsResult<JsValue> {
    let arr = JsArray::new(cx)?;
    for r in ranges.as_slice() {
        let pair = JsArray::new(cx)?;
        pair.push(JsValue::from(r.start_ms as f64), cx)?;
        pair.push(JsValue::from(r.end_ms as f64), cx)?;
        arr.push(pair, cx)?;
    }
    Ok(arr.into())
}

fn new_source(_: &JsValue, _: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let mut s = store(cx)?.borrow_mut();
    if s.sources.len() >= MAX_SOURCES {
        return Err(media_err("MediaSource limit exceeded"));
    }
    let id = s.alloc_id()?;
    s.sources.insert(id, MediaSource::default());
    Ok(id.into())
}

fn add_sb(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let id = arg_u32(args, 0)?;
    let mime = arg_str(args, 1)?;
    let mut s = store(cx)?.borrow_mut();
    let ms = s.source_mut(id)?;
    let idx = ms.add_source_buffer(&mime).map_err(map_media_err)?;
    Ok((idx as u32).into())
}

fn source_state(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let id = arg_u32(args, 0)?;
    let (ready, dur) = {
        let s = store(cx)?.borrow();
        let ms = s.source(id)?;
        let ready = match ms.ready_state {
            ReadyState::Closed => "closed",
            ReadyState::Open => "open",
            ReadyState::Ended => "ended",
        };
        (ready, ms.duration_ms)
    };
    let obj = JsObject::with_object_proto(cx.intrinsics());
    obj.set(js_string!("readyState"), JsString::from(ready), false, cx)?;
    obj.set(
        js_string!("durationMs"),
        dur.map_or(JsValue::null(), |d| JsValue::from(d as f64)),
        false,
        cx,
    )?;
    Ok(obj.into())
}

fn set_duration(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let id = arg_u32(args, 0)?;
    let ms_val = args
        .get(1)
        .and_then(JsValue::as_number)
        .ok_or_else(|| media_err("Expected number"))?;
    let mut s = store(cx)?.borrow_mut();
    let ms = s.source_mut(id)?;
    ms.duration_ms = (ms_val >= 0.0).then_some(ms_val as u64);
    Ok(JsValue::undefined())
}

fn end_source(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let id = arg_u32(args, 0)?;
    let mut s = store(cx)?.borrow_mut();
    let ms = s.source_mut(id)?;
    ms.end_of_stream().map_err(map_media_err)?;
    Ok(JsValue::undefined())
}

fn sb_buffered(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let id = arg_u32(args, 0)?;
    let idx = arg_u32(args, 1)? as usize;
    let ranges = {
        let s = store(cx)?.borrow();
        let ms = s.source(id)?;
        let sb = ms
            .buffer(idx)
            .ok_or_else(|| media_err("Unknown SourceBuffer"))?;
        sb.buffered()
    };
    ranges_to_js(&ranges, cx)
}

fn sb_append(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let id = arg_u32(args, 0)?;
    let idx = arg_u32(args, 1)? as usize;
    let start_ms = arg_u64(args, 2)?;
    let dur_ms = arg_u64(args, 3)?;
    let obj = args
        .get(4)
        .and_then(JsValue::as_object)
        .ok_or_else(|| media_err("Expected Uint8Array"))?;
    let bytes = JsUint8Array::from_object(obj)?.to_vec(cx)?;
    let mut s = store(cx)?.borrow_mut();
    let ms = s.source_mut(id)?;
    let sb = ms
        .buffer_mut(idx)
        .ok_or_else(|| media_err("Unknown SourceBuffer"))?;
    sb.append_buffer(start_ms, dur_ms, &bytes)
        .map_err(map_media_err)?;
    Ok(JsValue::undefined())
}

fn sb_remove(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let id = arg_u32(args, 0)?;
    let idx = arg_u32(args, 1)? as usize;
    let start_ms = arg_u64(args, 2)?;
    let end_ms = arg_u64(args, 3)?;
    let mut s = store(cx)?.borrow_mut();
    let ms = s.source_mut(id)?;
    let sb = ms
        .buffer_mut(idx)
        .ok_or_else(|| media_err("Unknown SourceBuffer"))?;
    sb.remove(start_ms, end_ms).map_err(map_media_err)?;
    Ok(JsValue::undefined())
}

fn sb_abort(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let id = arg_u32(args, 0)?;
    let idx = arg_u32(args, 1)? as usize;
    let mut s = store(cx)?.borrow_mut();
    let ms = s.source_mut(id)?;
    let sb = ms
        .buffer_mut(idx)
        .ok_or_else(|| media_err("Unknown SourceBuffer"))?;
    sb.abort();
    Ok(JsValue::undefined())
}

fn create_url(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let ms_id = arg_u32(args, 0)?;
    let mut s = store(cx)?.borrow_mut();
    if s.source(ms_id).is_err() || s.urls.len() >= MAX_URLS {
        return Err(media_err("Cannot allocate MediaSource URL"));
    }
    let url = format!("blob:otherwise/{ms_id}");
    s.urls.insert(url.clone(), ms_id);
    Ok(JsString::from(url).into())
}

fn revoke_url(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let url = arg_str(args, 0)?;
    store(cx)?.borrow_mut().urls.remove(&url);
    Ok(JsValue::undefined())
}

fn ensure_session(_: &JsValue, _: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let mut s = store(cx)?.borrow_mut();
    if s.sessions.len() >= MAX_SESSIONS {
        return Err(media_err("Media element limit exceeded"));
    }
    let id = s.alloc_id()?;
    s.sessions.insert(id, PlaybackSession::default());
    Ok(id.into())
}

fn attach_url(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let sid = arg_u32(args, 0)?;
    let url = arg_str(args, 1)?;
    let mut s = store(cx)?.borrow_mut();
    let ms_id = s.urls.get(&url).copied();
    let source = ms_id
        .and_then(|id| s.sources.remove(&id))
        .unwrap_or_default();
    if let Some(id) = ms_id {
        s.attached.insert(id, sid);
    }
    let session = s
        .sessions
        .get_mut(&sid)
        .ok_or_else(|| media_err("Unknown media session"))?;
    *session = PlaybackSession::new(source);
    Ok(JsValue::undefined())
}

fn session_state(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let sid = arg_u32(args, 0)?;
    let (pos, dur, paused, ended, ready, muted, volume) = {
        let s = store(cx)?.borrow();
        let sess = s
            .sessions
            .get(&sid)
            .ok_or_else(|| media_err("Unknown media session"))?;
        let ready = if sess.source.buffered().is_empty() {
            0u8
        } else if sess.waiting_for_data {
            2u8
        } else {
            4u8
        };
        (
            sess.position_ms,
            sess.source.duration_ms,
            sess.paused,
            sess.ended,
            ready,
            sess.muted,
            sess.volume,
        )
    };
    let obj = JsObject::with_object_proto(cx.intrinsics());
    obj.set(
        js_string!("positionMs"),
        JsValue::from(pos as f64),
        false,
        cx,
    )?;
    obj.set(
        js_string!("durationMs"),
        dur.map_or(JsValue::null(), |d| JsValue::from(d as f64)),
        false,
        cx,
    )?;
    obj.set(js_string!("paused"), JsValue::from(paused), false, cx)?;
    obj.set(js_string!("ended"), JsValue::from(ended), false, cx)?;
    obj.set(js_string!("readyState"), JsValue::from(ready), false, cx)?;
    obj.set(js_string!("muted"), JsValue::from(muted), false, cx)?;
    obj.set(
        js_string!("volume"),
        JsValue::from(f64::from(volume)),
        false,
        cx,
    )?;
    Ok(obj.into())
}

fn session_buffered(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let sid = arg_u32(args, 0)?;
    let ranges = {
        let s = store(cx)?.borrow();
        let sess = s
            .sessions
            .get(&sid)
            .ok_or_else(|| media_err("Unknown media session"))?;
        sess.source.buffered()
    };
    ranges_to_js(&ranges, cx)
}

fn session_seek(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let sid = arg_u32(args, 0)?;
    let pos_ms = arg_u64(args, 1)?;
    let mut s = store(cx)?.borrow_mut();
    let sess = s
        .sessions
        .get_mut(&sid)
        .ok_or_else(|| media_err("Unknown media session"))?;
    sess.seek(pos_ms);
    Ok(JsValue::undefined())
}

fn session_play(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let sid = arg_u32(args, 0)?;
    let play = args
        .get(1)
        .and_then(JsValue::as_boolean)
        .ok_or_else(|| media_err("Expected boolean"))?;
    let mut s = store(cx)?.borrow_mut();
    let sess = s
        .sessions
        .get_mut(&sid)
        .ok_or_else(|| media_err("Unknown media session"))?;
    if play {
        sess.play();
    } else {
        sess.pause();
    }
    Ok(JsValue::undefined())
}

fn session_audio(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let sid = arg_u32(args, 0)?;
    let mut s = store(cx)?.borrow_mut();
    let sess = s
        .sessions
        .get_mut(&sid)
        .ok_or_else(|| media_err("Unknown media session"))?;
    if let Some(m) = args.get(1).and_then(JsValue::as_boolean) {
        sess.muted = m;
    }
    if let Some(v) = args.get(2).and_then(JsValue::as_number)
        && v.is_finite()
        && v >= 0.0
    {
        sess.volume = (v as f32).clamp(0.0, 1.0);
    }
    Ok(JsValue::undefined())
}

fn session_hidden(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let sid = arg_u32(args, 0)?;
    let hidden = args
        .get(1)
        .and_then(JsValue::as_boolean)
        .ok_or_else(|| media_err("Expected boolean"))?;
    let mut s = store(cx)?.borrow_mut();
    let sess = s
        .sessions
        .get_mut(&sid)
        .ok_or_else(|| media_err("Unknown media session"))?;
    sess.set_video_hidden(hidden);
    Ok(JsValue::undefined())
}
