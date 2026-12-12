((native) => {
  for (const k of Object.keys(native)) delete globalThis[k];

  const sbIds = new WeakMap();
  const msIds = new WeakMap();
  const elSessions = new WeakMap();
  const secret = {};

  function domError(message, name) {
    return Object.assign(new Error(message), { name });
  }

  function asBytes(input) {
    let view;
    if (input instanceof ArrayBuffer) {
      view = new Uint8Array(input);
    } else if (ArrayBuffer.isView(input)) {
      view = new Uint8Array(input.buffer, input.byteOffset, input.byteLength);
    } else {
      throw new TypeError("Expected BufferSource");
    }
    return new Uint8Array(view);
  }

  class TimeRanges {
    constructor(token, ranges) {
      if (token !== secret) throw new TypeError("Illegal constructor");
      this._ranges = ranges;
    }
    get length() { return this._ranges.length; }
    start(i) {
      if (i < 0 || i >= this._ranges.length) throw domError("IndexSizeError", "IndexSizeError");
      return this._ranges[i][0] / 1000;
    }
    end(i) {
      if (i < 0 || i >= this._ranges.length) throw domError("IndexSizeError", "IndexSizeError");
      return this._ranges[i][1] / 1000;
    }
  }

  class SourceBuffer {
    constructor(token, msId, sbIndex) {
      if (token !== secret) throw new TypeError("Illegal constructor");
      sbIds.set(this, { msId, sbIndex });
      this.timestampOffset = 0;
    }
    get updating() { return false; }
    get buffered() {
      const { msId, sbIndex } = sbIds.get(this);
      return new TimeRanges(secret, native.__media_sb_buffered(msId, sbIndex));
    }
    appendBuffer(data, startSec, durationSec) {
      const { msId, sbIndex } = sbIds.get(this);
      const bytes = asBytes(data);
      let startMs;
      if (typeof startSec === "number") {
        startMs = Math.max(0, Math.round(startSec * 1000));
      } else {
        const cur = native.__media_sb_buffered(msId, sbIndex);
        startMs = cur.length ? cur[cur.length - 1][1] : Math.max(0, Math.round(this.timestampOffset * 1000));
      }
      const durMs = typeof durationSec === "number" ? Math.round(durationSec * 1000) : 2000;
      native.__media_sb_append(msId, sbIndex, startMs, durMs, bytes);
    }
    remove(startSec, endSec) {
      const { msId, sbIndex } = sbIds.get(this);
      native.__media_sb_remove(msId, sbIndex, Math.round(startSec * 1000), Math.round(endSec * 1000));
    }
    abort() {
      const { msId, sbIndex } = sbIds.get(this);
      native.__media_sb_abort(msId, sbIndex);
    }
  }

  class MediaSource {
    constructor() {
      const id = native.__media_new_source();
      msIds.set(this, id);
      this._buffers = [];
    }
    get readyState() {
      return native.__media_state(msIds.get(this)).readyState;
    }
    get duration() {
      const d = native.__media_state(msIds.get(this)).durationMs;
      return d === null ? NaN : d / 1000;
    }
    set duration(sec) {
      const ms = Number.isFinite(sec) && sec >= 0 ? Math.round(sec * 1000) : -1;
      native.__media_set_duration(msIds.get(this), ms);
    }
    get sourceBuffers() { return [...this._buffers]; }
    addSourceBuffer(mime) {
      const msId = msIds.get(this);
      const sbIndex = native.__media_add_sb(msId, String(mime));
      const sb = new SourceBuffer(secret, msId, sbIndex);
      this._buffers.push(sb);
      return sb;
    }
    endOfStream() {
      native.__media_end(msIds.get(this));
    }
    static isTypeSupported(mime) {
      const m = String(mime).toLowerCase();
      return m.startsWith("audio/") || m.startsWith("video/");
    }
  }

  const urlObj = globalThis.URL && typeof globalThis.URL === "function"
    ? globalThis.URL
    : class URL { constructor(u) { this.href = String(u); } };

  urlObj.createObjectURL = (obj) => {
    if (!(obj instanceof MediaSource) || !msIds.has(obj)) {
      throw new TypeError("Expected MediaSource");
    }
    return native.__media_create_url(msIds.get(obj));
  };
  urlObj.revokeObjectURL = (u) => {
    native.__media_revoke_url(String(u));
  };

  function ensureSession(el) {
    let sid = elSessions.get(el);
    if (sid === undefined) {
      sid = native.__media_ensure_session();
      elSessions.set(el, sid);
    }
    return sid;
  }

  function installElement(proto) {
    Object.defineProperties(proto, {
      src: {
        get() { return this.getAttribute("src") ?? ""; },
        set(val) {
          const url = String(val);
          this.setAttribute("src", url);
          const sid = ensureSession(this);
          native.__media_attach_url(sid, url);
        },
        configurable: true,
      },
      currentTime: {
        get() { return native.__media_session_state(ensureSession(this)).positionMs / 1000; },
        set(sec) { native.__media_seek(ensureSession(this), Math.max(0, Math.round(Number(sec) * 1000))); },
        configurable: true,
      },
      duration: {
        get() {
          const d = native.__media_session_state(ensureSession(this)).durationMs;
          return d === null ? NaN : d / 1000;
        },
        configurable: true,
      },
      paused: {
        get() { return native.__media_session_state(ensureSession(this)).paused; },
        configurable: true,
      },
      ended: {
        get() { return native.__media_session_state(ensureSession(this)).ended; },
        configurable: true,
      },
      readyState: {
        get() { return native.__media_session_state(ensureSession(this)).readyState; },
        configurable: true,
      },
      muted: {
        get() { return native.__media_session_state(ensureSession(this)).muted; },
        set(v) { native.__media_set_audio(ensureSession(this), Boolean(v), -1); },
        configurable: true,
      },
      volume: {
        get() { return native.__media_session_state(ensureSession(this)).volume; },
        set(v) { native.__media_set_audio(ensureSession(this), null, Number(v)); },
        configurable: true,
      },
      buffered: {
        get() {
          return new TimeRanges(secret, native.__media_session_buffered(ensureSession(this)));
        },
        configurable: true,
      },
    });
    proto.play = async function play() {
      native.__media_play(ensureSession(this), true);
    };
    proto.pause = function pause() {
      native.__media_play(ensureSession(this), false);
    };
    proto.setHidden = function setHidden(hidden) {
      native.__media_set_hidden(ensureSession(this), Boolean(hidden));
    };
  }

  Object.defineProperties(globalThis, {
    MediaSource: { value: MediaSource, configurable: true },
    SourceBuffer: { value: SourceBuffer, configurable: true },
    TimeRanges: { value: TimeRanges, configurable: true },
    URL: { value: urlObj, configurable: true },
  });

  return installElement;
})({
  __media_new_source: globalThis.__media_new_source,
  __media_add_sb: globalThis.__media_add_sb,
  __media_state: globalThis.__media_state,
  __media_set_duration: globalThis.__media_set_duration,
  __media_end: globalThis.__media_end,
  __media_sb_buffered: globalThis.__media_sb_buffered,
  __media_sb_append: globalThis.__media_sb_append,
  __media_sb_remove: globalThis.__media_sb_remove,
  __media_sb_abort: globalThis.__media_sb_abort,
  __media_create_url: globalThis.__media_create_url,
  __media_revoke_url: globalThis.__media_revoke_url,
  __media_ensure_session: globalThis.__media_ensure_session,
  __media_attach_url: globalThis.__media_attach_url,
  __media_session_state: globalThis.__media_session_state,
  __media_session_buffered: globalThis.__media_session_buffered,
  __media_seek: globalThis.__media_seek,
  __media_play: globalThis.__media_play,
  __media_set_audio: globalThis.__media_set_audio,
  __media_set_hidden: globalThis.__media_set_hidden,
});
