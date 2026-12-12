((start, schedule) => {
  delete globalThis.__fetch;
  const pending = new Map();
  class AbortSignal extends EventTarget {
    constructor() { super(); this.aborted = false; }
    throwIfAborted() { if (this.aborted) throw this.reason; }
    static abort(reason) {
      const controller = new AbortController();
      controller.abort(reason);
      return controller.signal;
    }
  }
  class AbortController {
    constructor() { this.signal = new AbortSignal(); }
    abort(reason = Object.assign(new Error("Aborted"), {name:"AbortError"})) {
      if (this.signal.aborted) return;
      this.signal.aborted = true;
      this.signal.reason = reason;
      this.signal.dispatchEvent(new Event("abort"));
    }
  }
  class Request {
    constructor(input, options = {}) {
      const old = input instanceof Request ? input : null;
      this.url = old ? old.url : String(input);
      this.method = String(options.method ?? old?.method ?? "GET").toUpperCase();
      this.signal = options.signal ?? old?.signal ?? new AbortSignal();
      this.credentials = options.credentials ?? old?.credentials ?? "same-origin";
      this.body = options.body ?? old?.body ?? null;
      if (!["GET","POST"].includes(this.method) || (this.method === "GET" && this.body !== null) ||
          options.headers || !["same-origin","omit","include"].includes(this.credentials) ||
          (options.mode && options.mode !== "cors") || options.redirect)
        throw new TypeError("Unsupported fetch options");
      if (this.body !== null) this.body = String(this.body);
    }
  }
  class Response {
    constructor(body = "", init = {}) {
      this.status = init.status ?? 200;
      this.ok = this.status >= 200 && this.status < 300;
      this.url = init.url ?? "";
      this.bodyUsed = false;
      this._text = String(body);
    }
    async text() {
      if (this.bodyUsed) throw new TypeError("Body already read");
      this.bodyUsed = true;
      return this._text;
    }
    async json() { return JSON.parse(await this.text()); }
  }
  function fetch(input, init) {
    return new Promise((resolve, reject) => {
      const request = new Request(input, init);
      const signal = request.signal;
      signal.throwIfAborted();
      let id;
      const abort = () => {
        if (id !== undefined) pending.delete(id);
        reject(signal.reason);
      };
      signal.addEventListener("abort", abort, {once:true});
      schedule(() => {
        if (signal.aborted) return;
        try {
          id = start(request.url, request.method, request.body ?? "", request.credentials);
          pending.set(id, {resolve, reject, signal, abort});
        } catch (e) { signal.removeEventListener("abort",abort); reject(e); }
      }, 0);
    });
  }
  Object.assign(globalThis, {fetch, Request, Response, AbortController, AbortSignal});
  return (id, status, url, text) => {
    const task = pending.get(id);
    if (!task) return;
    pending.delete(id);
    task.signal.removeEventListener("abort",task.abort);
    if (status === 0) task.reject(new TypeError("Fetch failed"));
    else task.resolve(new Response(text,{status,url}));
  };
})(globalThis.__fetch, globalThis.setTimeout);
