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
        if (!capture && event.type === "click" && typeof node.onclick === "function") {
          if (node.onclick.call(node, event) === false) event.preventDefault();
        }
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
    get isConnected() { return this.getRootNode({composed:true}) === document; }
    setAttribute(name, value) {
      name = String(name).toLowerCase();
      value = String(value);
      const old = this.getAttribute(name);
      op("setAttr", ids.get(this), name, value);
      changed(this, name, old, value);
      flush();
    }
    removeAttribute(name) {
      name = String(name).toLowerCase();
      const old = this.getAttribute(name);
      if (old === null) return;
      op("removeAttr", ids.get(this), name);
      changed(this, name, old, null);
      flush();
    }
    appendChild(child) {
      const moving = child.isConnected;
      op("append", ids.get(this), ids.get(child));
      unlink(child);
      connect(this, child);
      if (moving || this.isConnected) {
        const nodes = subtree(child);
        if (moving) for (const n of nodes) react(n, "disconnectedCallback");
        if (this.isConnected) for (const n of nodes) {
          if (states.has(n)) react(n, "connectedCallback");
          else upgrade(n);
        }
        flush();
      }
      return child;
    }
    removeChild(child) {
      if (parents.get(child) !== this) throw new Error("NotFoundError");
      child.remove();
      return child;
    }
    remove() {
      if (!parents.has(this)) return;
      const connected = this.isConnected;
      op("detach", ids.get(this));
      unlink(this);
      if (connected) for (const n of subtree(this)) react(n, "disconnectedCallback");
      flush();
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
  const definitions = new Map(), names = new Map(), waiting = new Map();
  const observed = new Map(), reactions = [];
  let draining = false;
  function react(node, method, ...args) {
    if (states.get(node) === "custom") reactions.push({node, method, args});
  }
  function changed(node, name, old, value) {
    if (observed.get(node.localName)?.has(name))
      react(node, "attributeChangedCallback", name, old, value, null);
  }
  function flush() {
    if (draining || !reactions.length) return;
    draining = true;
    try {
      for (let i=0; i<reactions.length; ++i) {
        if (i >= 16384) throw new RangeError("Reaction limit");
        const {node, method, args} = reactions[i];
        try { node[method]?.(...args); } catch { /* Continue with other reactions. */ }
      }
    } finally { reactions.length = 0; draining = false; }
  }
  const construction = [], states = new WeakMap();
  class Element extends Node {}
  class HTMLElement extends Element {
    constructor(secret, id) {
      if (secret === key) { super(key, id); return; }
      const name = names.get(new.target);
      if (!name) throw new TypeError("Illegal constructor");
      const frame = construction[construction.length - 1];
      if (frame?.ctor === new.target) {
        if (frame.used) throw new TypeError("Already constructed");
        frame.used = true;
        return frame.node;
      }
      super(key, op("element", 0, name));
      states.set(this, "custom");
    }
  }
  function subtree(root) {
    const stack = [root], result = [];
    while (stack.length) {
      const node = stack.pop();
      result.push(node);
      const kids = children.get(node);
      for (let i = kids.length - 1; i >= 0; --i) stack.push(kids[i]);
      if (roots.has(node)) stack.push(roots.get(node));
    }
    return result;
  }
  function upgrade(node) {
    if (states.has(node) || !(node instanceof HTMLElement)) return;
    const ctor = definitions.get(node.localName);
    if (!ctor) return;
    states.set(node, "failed");
    const frame = {node, ctor, used:false};
    construction.push(frame);
    try {
      Object.setPrototypeOf(node, ctor.prototype);
      if (new ctor() !== node || !frame.used) return;
      states.set(node, "custom");
      for (const name of observed.get(node.localName)) {
        const value = node.getAttribute(name);
        if (value !== null) changed(node, name, null, value);
      }
      if (node.isConnected) react(node, "connectedCallback");
    } catch {
      // An exception must not retry the constructor or abort sibling upgrades.
    } finally { construction.pop(); }
  }
  const validName = name => /^[a-z][a-z0-9._-]*-[a-z0-9._-]*$/.test(name) &&
    !["annotation-xml","color-profile","font-face","font-face-src","font-face-uri",
      "font-face-format","font-face-name","missing-glyph"].includes(name);
  const customElements = {
    define(name, ctor, options) {
      name = String(name);
      if (!validName(name) || typeof ctor !== "function" ||
          !(ctor.prototype instanceof HTMLElement) || options?.extends !== undefined ||
          names.has(ctor) || definitions.has(name)) throw new TypeError("Invalid definition");
      const attrs = new Set(Array.from(ctor.observedAttributes ?? [], String));
      if (names.has(ctor) || definitions.has(name)) throw new TypeError("Duplicate definition");
      observed.set(name, attrs);
      definitions.set(name, ctor);
      names.set(ctor, name);
      for (const node of subtree(document)) upgrade(node);
      flush();
      waiting.get(name)?.resolve(ctor);
      waiting.delete(name);
    },
    get(name) { return definitions.get(String(name)); },
    upgrade(root) { for (const node of subtree(root)) upgrade(node); flush(); },
    whenDefined(name) {
      name = String(name);
      if (!validName(name)) return Promise.reject(new SyntaxError(name));
      if (definitions.has(name)) return Promise.resolve(definitions.get(name));
      if (!waiting.has(name)) {
        let resolve;
        const promise = new Promise(r => resolve = r);
        waiting.set(name, {promise, resolve});
      }
      return waiting.get(name).promise;
    }
  };
  class ShadowRoot extends Node {
    get host() { return hosts.get(this); }
    get mode() { return modes.get(this); }
  }
  class Document extends Node {
    get body() { return this.querySelector("body"); }
    get documentElement() { return this.querySelector("html"); }
    getElementById(id) { return walk(this, n => n.nodeType === 1 && n.getAttribute("id") === id); }
    createElement(tag) {
      const node = new HTMLElement(key, op("element", 0, String(tag).toLowerCase()));
      upgrade(node);
      flush();
      return node;
    }
    createTextNode(text) { return new Node(key, op("newText", 0, String(text))); }
  }
  const document = new Document(key, 0);
  const stack = [document];
  while (stack.length) {
    const parent = stack.pop();
    const list = op("children", ids.get(parent));
    if (list) for (const id of list.split(",")) {
      const Type = op("type", Number(id)) === 1 ? HTMLElement : Node;
      const node = new Type(key, Number(id));
      connect(parent,node);
      stack.push(node);
    }
  }
  Object.assign(globalThis, {document, Node, Element, HTMLElement, customElements, ShadowRoot, Document, Event, EventTarget});
  listeners.set(globalThis, []);
  for(const name of ["addEventListener","removeEventListener","dispatchEvent"]) {
    globalThis[name] = EventTarget.prototype[name].bind(globalThis);
  }
  return (clickId) => {
    if (clickId !== undefined) {
      const node = weak[clickId] && deref(weak[clickId]);
      return !!node && node.dispatchEvent(new Event("click", {bubbles:true, composed:true, cancelable:true}));
    }
    let dead = "";
    for(let i=1; i<weak.length; ++i) {
      if (weak[i] && !deref(weak[i])) { dead += i + ","; weak[i] = null; }
    }
    return dead;
  };
})(globalThis.__dom);

