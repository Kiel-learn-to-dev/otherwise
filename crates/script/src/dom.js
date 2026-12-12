((op) => {
  delete globalThis.__dom;
  const ids = new WeakMap(), parents = new WeakMap(), children = new WeakMap();
  const key = {};
  const roots=new WeakMap(), hosts=new WeakMap(), modes=new WeakMap();
  const weak = [], deref = Function.prototype.call.bind(WeakRef.prototype.deref);
  const listeners = new WeakMap();
  const paths = new WeakMap();
  const captureOf = options => typeof options === "boolean" ? options : !!options?.capture;
  class Event {
    constructor(type, init = {}) {
      this.type = String(type);
      this.eventPhase = 0;
      this.composed = !!init.composed;
      this.bubbles = !!init.bubbles;
      this.cancelable = !!init.cancelable;
      this.defaultPrevented = false;
    }
    composedPath() {
      const state = paths.get(this);
      return state ? state.path.slice(state.start).map(entry => entry.node) : [];
    }
    preventDefault() { if (this.cancelable) this.defaultPrevented = true; }
    stopImmediatePropagation() { this.immediate = this.stopped = true; }
    stopPropagation() { this.stopped = true; }
  }
  class EventTarget {
    constructor() { listeners.set(this, []); }
    addEventListener(type, fn, options) {
      if (typeof fn !== "function") return;
      const list = listeners.get(this), capture = captureOf(options);
      if (list.some(l => l.type === type && l.fn === fn && l.capture === capture)) return;
      if (list.length >= 256) throw new RangeError("Listener limit");
      list.push({type, fn, capture, once: !!options?.once});
    }
    removeEventListener(type, fn, options) {
      const list = listeners.get(this), capture = captureOf(options);
      const i = list.findIndex(l => l.type === type && l.fn === fn && l.capture === capture);
      if (i >= 0) list.splice(i, 1);
    }
    dispatchEvent(event) {
      if (!(event instanceof Event) || paths.has(event)) throw new TypeError("Invalid event");
      event.immediate = event.stopped = false;
      const path = [];
      let target = this, start = 0;
      for (let node = this; node; node = parents.get(node)) {
        path.push({node, target, start});
        while (hosts.has(node) && event.composed) {
          if (modes.get(node) === "closed") start = path.length;
          node = target = hosts.get(node);
          path.push({node, target, start});
        }
      }
      function invoke(entry, capture) {
        const {node, target, start} = entry;
        paths.set(event, {path, start});
        event.target = target;
        event.currentTarget = node;
        event.eventPhase = node === target ? 2 : capture ? 1 : 3;
        const list = listeners.get(node);
        for (const l of list.slice()) {
          if (l.capture !== capture || l.type !== event.type || !list.includes(l)) continue;
          if (l.once) list.splice(list.indexOf(l), 1);
          l.fn.call(node, event);
          if (event.immediate) break;
        }
      }
      try {
        for (let i = path.length - 1; i > 0 && !event.stopped; --i) invoke(path[i], true);
        if (!event.stopped) {
          invoke(path[0], true);
          if (!event.immediate) invoke(path[0], false);
        }
        for (let i = 1; i < path.length && !event.stopped; ++i) {
          if (event.bubbles || path[i].node === path[i].target) invoke(path[i], false);
        }
      } finally {
        paths.delete(event);
        event.target = target;
        event.currentTarget = null;
        event.eventPhase = 0;
      }
      return !event.defaultPrevented;
    }
  }
  class Node extends EventTarget {
    constructor(secret, id) {
      if (secret !== key) throw new TypeError("Illegal constructor");
      super();
      ids.set(this, id);
      weak[id] = new WeakRef(this);
      children.set(this, []);
    }
    attachShadow({mode}) {
      if (mode !== "open" && mode !== "closed") throw new TypeError("Invalid mode");
      const root = new ShadowRoot(key, op("shadow", ids.get(this)));
      roots.set(this,root);
      hosts.set(root,this);
      modes.set(root,mode);
      return root;
    }
    get shadowRoot() {
      const root = roots.get(this);
      return modes.get(root) === "open" ? root : null;
    }
    getRootNode(options) {
      let node=this;
      while (true) {
        const parent=parents.get(node) ?? (options?.composed && hosts.get(node));
        if (!parent) return node;
        node=parent;
      }
    }
    get nodeType() { return op("type", ids.get(this)); }
    get localName() { return op("tag", ids.get(this)); }
    get tagName() { return this.localName?.toUpperCase(); }
    get parentNode() { return parents.get(this) ?? null; }
    get childNodes() { return children.get(this).slice(); }
    get firstChild() { return children.get(this)[0] ?? null; }
    get id() { return this.getAttribute("id") ?? ""; }
    set id(value) { this.setAttribute("id", value); }
    get className() { return this.getAttribute("class") ?? ""; }
    set className(value) { this.setAttribute("class", value); }
    getAttribute(name) { return op("attr", ids.get(this), String(name).toLowerCase()); }
    setAttribute(name, value) { op("setAttr", ids.get(this), String(name).toLowerCase(), String(value)); }
    appendChild(child) {
      op("append", ids.get(this), ids.get(child));
      unlink(child);
      connect(this, child);
      return child;
    }
    removeChild(child) {
      if (parents.get(child) !== this) throw new Error("NotFoundError");
      child.remove();
      return child;
    }
    remove() {
      if (parents.has(this)) { op("detach", ids.get(this)); unlink(this); }
    }
    get textContent() {
      if (this.nodeType === 3) return op("text", ids.get(this));
      const parts = [];
      walk(this, n => { if (n.nodeType === 3) parts.push(n.textContent); });
      return parts.join("");
    }
    set textContent(value) {
      const text = String(value ?? "");
      if (this.nodeType === 3) return op("setText", ids.get(this), text);
      const replacement = text ? document.createTextNode(text) : null;
      for (const child of this.childNodes) child.remove();
      if (replacement) this.appendChild(replacement);
    }
    querySelector(s) {
      return walk(this, n => n.nodeType === 1 && (s.startsWith("#") ? n.id === s.slice(1) :
        s.startsWith(".") ? n.className.split(/\s+/).includes(s.slice(1)) : n.localName === s.toLowerCase()));
    }
  }
  function connect(p, n) { parents.set(n,p); children.get(p).push(n); }
  function unlink(n) {
    const p = parents.get(n);
    if (!p) return;
    const list = children.get(p);
    list.splice(list.indexOf(n), 1);
    parents.delete(n);
  }
  function walk(root, visit) {
    const stack = root.childNodes.reverse();
    while (stack.length) {
      const n = stack.pop();
      if (visit(n)) return n;
      const list = children.get(n);
      for (let i = list.length - 1; i >= 0; --i) stack.push(list[i]);
    }
    return null;
  }
  class ShadowRoot extends Node {
    get host() { return hosts.get(this); }
    get mode() { return modes.get(this); }
  }
  class Document extends Node {
    get body() { return this.querySelector("body"); }
    get documentElement() { return this.querySelector("html"); }
    getElementById(id) { return walk(this, n => n.nodeType === 1 && n.getAttribute("id") === id); }
    createElement(tag) { return new Node(key, op("element", 0, String(tag).toLowerCase())); }
    createTextNode(text) { return new Node(key, op("newText", 0, String(text))); }
  }
  const document = new Document(key, 0);
  const stack = [document];
  while (stack.length) {
    const parent = stack.pop();
    const list = op("children", ids.get(parent));
    if (list) for (const id of list.split(",")) {
      const node = new Node(key, Number(id));
      connect(parent,node);
      stack.push(node);
    }
  }
  Object.assign(globalThis, {document, Node, ShadowRoot, Document, Event, EventTarget});
  listeners.set(globalThis, []);
  for(const name of ["addEventListener","removeEventListener","dispatchEvent"]) {
    globalThis[name] = EventTarget.prototype[name].bind(globalThis);
  }
  return () => {
    let dead = "";
    for(let i=1; i<weak.length; ++i) {
      if (weak[i] && !deref(weak[i])) { dead += i + ","; weak[i] = null; }
    }
    return dead;
  };
})(globalThis.__dom);

