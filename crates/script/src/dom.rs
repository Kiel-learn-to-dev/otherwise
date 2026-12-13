use crate::Realm;
use boa_engine::{
    Context, JsError, JsNativeError, JsResult, JsString, JsValue, NativeFunction, js_string,
};
use engine::dom::{Document, Handle, Kind};
use std::{
    cell::{Ref, RefCell},
    collections::HashMap,
};

struct Bridge {
    doc: Document,
    handles: Vec<Handle>,
    ids: HashMap<Handle, u32>,
    bytes_left: usize,
    version: u64,
}
fn invalid() -> JsError {
    JsNativeError::typ()
        .with_message("Invalid DOM operation")
        .into()
}
impl Bridge {
    fn register(&mut self, h: Handle) -> JsResult<u32> {
        if let Some(&i) = self.ids.get(&h) {
            return Ok(i);
        }
        if self.handles.len() >= 16384 {
            return Err(invalid());
        }
        let id = self.handles.len() as u32;
        self.ids.insert(h, id);
        self.handles.push(h);
        Ok(id)
    }
    fn handle(&self, n: usize) -> JsResult<Handle> {
        let h = *self.handles.get(n).ok_or_else(invalid)?;
        self.doc.kind(h).ok_or_else(invalid)?;
        Ok(h)
    }
}

impl Realm {
    pub fn attach(&mut self, doc: Document) -> JsResult<()> {
        if self.cx.has_data::<RefCell<Bridge>>() {
            return Err(invalid());
        }
        let root = doc.root();
        let mut bridge = Bridge {
            doc,
            handles: vec![],
            ids: HashMap::new(),
            bytes_left: 1 << 20,
            version: 0,
        };
        bridge.register(root)?;
        self.cx.insert_data(RefCell::new(bridge));
        self.cx.register_global_builtin_callable(
            js_string!("__dom"),
            4,
            NativeFunction::from_fn_ptr(call),
        )?;
        self.sweep = self.eval(include_str!("dom.js"))?.as_callable();
        crate::media::attach_elements(&mut self.cx)?;
        Ok(())
    }
    pub fn click(&mut self,h:Handle)->JsResult<bool>{
        let id=*self.cx.get_data::<RefCell<Bridge>>().ok_or_else(invalid)?.borrow().ids.get(&h).ok_or_else(invalid)?;
        let dispatch=self.sweep.as_ref().ok_or_else(invalid)?;
        let allowed=dispatch.call(&JsValue::undefined(),&[JsValue::from(id)],&mut self.cx)?.to_boolean();
        self.cx.run_jobs()?;
        Ok(allowed)
    }
    pub fn collect_detached(&mut self) -> JsResult<usize> {
        self.cx.clear_kept_objects();
        boa_engine::gc::force_collect();
        let sweep = self.sweep.as_ref().ok_or_else(invalid)?;
        let ids = sweep
            .call(&JsValue::undefined(), &[], &mut self.cx)?
            .as_string()
            .ok_or_else(invalid)?
            .to_std_string_lossy();
        self.cx.clear_kept_objects();
        let mut b = self
            .cx
            .get_data::<RefCell<Bridge>>()
            .ok_or_else(invalid)?
            .borrow_mut();
        let dead: Vec<_> = ids
            .split_terminator(',')
            .filter_map(|s| s.parse::<usize>().ok().and_then(|n| b.handle(n).ok()))
            .collect();
        for h in &dead {
            b.doc.detach(*h);
            b.doc.release_shadow(*h);
        }
        let mut released = 0;
        for h in dead {
            if b.doc.release_leaf(h) {
                b.ids.remove(&h);
                released += 1;
            }
        }
        Ok(released)
    }
    pub fn document(&self) -> Option<Ref<'_, Document>> {
        let bridge = self.cx.get_data::<RefCell<Bridge>>()?;
        Some(Ref::map(bridge.borrow(), |b| &b.doc))
    }
    pub fn revision(&self) -> u64 {
        self.cx
            .get_data::<RefCell<Bridge>>()
            .map_or(0, |b| b.borrow().version)
    }
}
fn call(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let string = |i: usize| {
        args.get(i)
            .and_then(JsValue::as_string)
            .filter(|s| s.len() <= 65536)
            .map(|s| s.to_std_string_lossy())
            .ok_or_else(invalid)
    };
    let id = |i: usize| {
        args.get(i)
            .and_then(JsValue::as_number)
            .filter(|n| n.fract() == 0. && *n >= 0.)
            .map(|n| n as usize)
            .ok_or_else(invalid)
    };
    let op = string(0)?;
    let mut b = cx
        .get_data::<RefCell<Bridge>>()
        .ok_or_else(invalid)?
        .try_borrow_mut()
        .map_err(|_| invalid())?;
    let h = b.handle(id(1)?)?;
    let js = |s: &str| JsValue::from(JsString::from(s));
    match op.as_str() {
        "children" => {
            let kids: Vec<_> = b.doc.children(h).collect();
            let mut result = Vec::with_capacity(kids.len());
            for kid in kids {
                result.push(b.register(kid)?.to_string());
            }
            return Ok(js(&result.join(",")));
        }
        "tag" => return Ok(b.doc.name(h).map_or_else(JsValue::null, |q| js(&q.local))),
        "attr" => return Ok(b.doc.attr(h, &string(2)?).map_or_else(JsValue::null, js)),
        "type" => {
            return Ok(match b.doc.kind(h) {
                Some(Kind::Element) => 1,
                Some(Kind::Text) => 3,
                Some(Kind::Document) => 9,
                Some(Kind::Fragment) => 11,
                _ => 8,
            }
            .into());
        }
        "text" => return Ok(js(b.doc.text(h).unwrap_or(""))),
        _ => {}
    }
    b.version = b.version.checked_add(1).ok_or_else(invalid)?;
    match op.as_str() {
        "shadow" => {
            if b.handles.len() >= 16384 {
                return Err(invalid());
            }
            let root = b.doc.attach_shadow(h).ok_or_else(invalid)?;
            return Ok(b.register(root)?.into());
        }
        "append" => {
            let child = b.handle(id(2)?)?;
            if !b.doc.append(h, child) {
                return Err(invalid());
            }
        }
        "detach" => {
            if !b.doc.detach(h) {
                return Err(invalid());
            }
        }
        "removeAttr" => {
            if !b.doc.remove_attr(h, &string(2)?) {
                return Err(invalid());
            }
        }
        "setAttr" => {
            let (key, value) = (string(2)?, string(3)?);
            b.bytes_left = b
                .bytes_left
                .checked_sub(key.len() + value.len())
                .ok_or_else(invalid)?;
            if !b.doc.set_attr(h, &key, &value) {
                return Err(invalid());
            }
        }
        "setText" | "element" | "newText" => {
            let s = string(2)?;
            b.bytes_left = b.bytes_left.checked_sub(s.len() + 16).ok_or_else(invalid)?;
            if op == "setText" {
                if !b.doc.set_text(h, &s) {
                    return Err(invalid());
                }
            } else {
                if b.handles.len() >= 16384 {
                    return Err(invalid());
                }
                let new = if op == "element" {
                    if s.is_empty() || s.len() > 256 {
                        return Err(invalid());
                    }
                    b.doc.create_element(&s)
                } else {
                    b.doc.create_text(&s)
                };
                return Ok(b.register(new)?.into());
            }
        }
        _ => return Err(invalid()),
    }
    Ok(JsValue::undefined())
}
#[cfg(test)]
mod tests {
    use crate::Realm;
    #[test]
    fn same_object_and_detach() {
        let mut r = Realm::new().unwrap();
        r.attach(engine::parse("<h1>Gió</h1><p id='p'>cũ</p>").unwrap())
            .unwrap();
        let ok=r.eval("const p=document.getElementById('p'); const same=p===document.querySelector('#p'); p.remove();const gone=!document.getElementById('p');p.textContent='Hà Nội';p.setAttribute('class','note');document.body.appendChild(p);same && gone && document.getElementById('p')===p && p.getAttribute('class')==='note'").unwrap();
        assert_eq!(ok.as_boolean(), Some(true));
        assert_eq!(r.document().unwrap().article().paragraphs, ["Hà Nội"]);
    }
    #[test]
    fn creation_and_cycle() {
        let mut r = Realm::new().unwrap();
        r.attach(engine::parse("<body></body>").unwrap()).unwrap();
        r.eval("const a=document.createElement('p');a.appendChild(document.createTextNode('Sông'));document.body.appendChild(a)").unwrap();
        assert!(r.eval("a.appendChild(document.body)").is_err());
        assert_eq!(r.document().unwrap().article().paragraphs, ["Sông"]);
        assert!(r.attach(engine::parse("<p>other").unwrap()).is_err());
    }
}

#[test]
fn shadow_boundaries() {
    let mut r = Realm::new().unwrap();
    r.attach(engine::parse("<div><p>light</p></div>").unwrap())
        .unwrap();
    r.eval("const host=document.querySelector('div'), root=host.attachShadow({mode:'closed'}), inner=root.appendChild(document.createElement('span')); if(root.host!==host || host.shadowRoot!==null || root.parentNode!==null || root.nodeType!==11 || document.querySelector('span') || inner.getRootNode()!==root || inner.getRootNode({composed:true})!==document || host.textContent!=='light') throw Error('boundary')").unwrap();
    assert!(r.eval("root.appendChild(host)").is_err());
    assert!(r.eval("host.attachShadow({mode:'open'})").is_err());
    r.eval("(()=>{const h=document.createElement('div'), s=h.attachShadow({mode:'open'}); if(h.shadowRoot!==s)throw Error(); s.addEventListener('x',()=>h)})()").unwrap();
    assert_eq!(r.collect_detached().unwrap(), 2);
}

#[test]
fn shadow_events() {
    let mut r = Realm::new().unwrap();
    r.attach(engine::parse("<div><x-note id='old'></x-note></div>").unwrap())
        .unwrap();
    r.eval(r#"
const h=document.querySelector('div'), s=h.attachShadow({mode:'closed'}), x=s.appendChild(document.createElement('p'));
let seen=[];
document.addEventListener('e',e=>seen.push(e.eventPhase,e.target===h,e.composedPath()[0]===h),true);
s.addEventListener('e',e=>seen.push(e.target===x,e.composedPath()[0]===x));
x.dispatchEvent(new Event('e',{bubbles:true}));
x.addEventListener('e',()=>h.remove());
h.addEventListener('e',e=>seen.push(e.target===h));
const e=new Event('e',{composed:true,bubbles:true});
x.dispatchEvent(e);
if(seen.join()!= 'true,true,1,true,true,true,true,true' || e.composedPath().length)throw Error(seen);
 "#).unwrap();
}

#[test]
fn custom_upgrade() {
    let mut r = Realm::new().unwrap();
    r.attach(engine::parse("<div><x-note id='old'></x-note></div>").unwrap())
        .unwrap();
    r.eval(r#"
const old=document.getElementById('old');
let calls=0, resolved=false;
class Note extends HTMLElement { constructor(){ super(); this.count=++calls; } }
customElements.whenDefined('x-note').then(C=>resolved=C===Note);
customElements.define('x-note',Note);
if(old!==document.querySelector('x-note') || !(old instanceof Note) || old.count!==1 || customElements.get('x-note')!==Note)throw Error('upgrade');
if(new Note().localName!=='x-note'||document.createElement('x-note').count!==3)throw Error('create');
let rejected=0;
for(const name of ['x-note','x-other','invalid']){
  try { customElements.define(name,Note); } catch { rejected++; }
}
if(rejected!==3) throw Error('duplicate');
 "#).unwrap();
    assert_eq!(r.eval("resolved").unwrap().as_boolean(), Some(true));
}

#[test]
fn custom_reactions() {
    let mut r = Realm::new().unwrap();
    r.attach(engine::parse("<div><x-note id='old'></x-note></div>").unwrap())
        .unwrap();
    r.eval(r#"
let log=[], failed=0;
class Note extends HTMLElement {
 static get observedAttributes(){return ['id','data-a'];}
 attributeChangedCallback(k,old,v){log.push([k,old,v].join('/')); if(v==='ok')this.id='updated';}
 connectedCallback(){log.push('in');Promise.resolve().then(()=>log.push('job'));}
 disconnectedCallback(){log.push('out');}
}
customElements.define('x-note',Note);
const box=document.querySelector('div'), note=box.firstChild;
note.setAttribute('data-a','ok');
note.removeAttribute('data-a');
document.body.appendChild(box);
box.remove();
if(note.isConnected || log.join()!=='id//old,in,data-a//ok,id/old/updated,data-a/ok/,out,in,out') throw Error(log);
customElements.define('x-bad',class extends HTMLElement {constructor(){super();failed++;throw Error();}});
const bad=document.createElement('x-bad');
document.body.appendChild(bad);
customElements.upgrade(bad);
if(failed!==1)throw Error();
 "#).unwrap();
    assert_eq!(
        r.eval("log.slice(-2).join()==='job,job'")
            .unwrap()
            .as_boolean(),
        Some(true)
    );
}
