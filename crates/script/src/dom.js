((op) => {
  delete globalThis.__dom;
  const ids = new WeakMap(), parents = new WeakMap(), children = new WeakMap();
  const key = {};
  class Node {
    constructor(secret, id) {
      if (secret !== key) throw new TypeError("Illegal constructor");
      ids.set(this, id);
      children.set(this, []);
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
  Object.assign(globalThis, {document, Node, Document});
})(globalThis.__dom);
