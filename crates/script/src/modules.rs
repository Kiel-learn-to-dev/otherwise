//! Virtual module paths resolved within the containing page directory.
//! No filesystem or network access. The coordinator supplies source bytes.
use crate::Realm;
use boa_engine::{
    Context, JsNativeError, JsResult, Module, Source,
    builtins::promise::PromiseState,
    module::{ModuleLoader, ModuleRequest, Referrer},
};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    path::Path,
    rc::Rc,
};
type Fetch = Box<dyn Fn(&str) -> Option<String>>;
pub(crate) struct Loader {
    fetch: Fetch,
    cache: RefCell<HashMap<String, Module>>,
    enabled: Cell<bool>,
}
impl Loader {
    pub fn new(fetch: Fetch) -> Self {
        Self {
            fetch,
            cache: RefCell::new(HashMap::new()),
            enabled: Cell::new(true),
        }
    }
}
fn failure() -> boa_engine::JsError {
    JsNativeError::typ()
        .with_message("Module not available")
        .into()
}
impl ModuleLoader for Loader {
    async fn load_imported_module(
        self: Rc<Self>,
        referrer: Referrer,
        request: ModuleRequest,
        context: &RefCell<&mut Context>,
    ) -> JsResult<Module> {
        let spec = request.specifier().to_std_string_lossy();
        if !spec.starts_with("./")
            || spec.len() > 1024
            || !spec
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"./_-".contains(&b))
            || spec[2..]
                .split('/')
                .any(|s| s.is_empty() || s == "." || s == "..")
        {
            return Err(failure());
        }
        let base = referrer
            .path()
            .and_then(Path::to_str)
            .and_then(|s| s.rsplit_once('/'))
            .map_or("", |(s, _)| s);
        let path = if base.is_empty() {
            spec[2..].to_owned()
        } else {
            format!("{base}/{}", &spec[2..])
        };
        if let Some(module) = self.cache.borrow().get(&path) {
            return Ok(module.clone());
        }
        if !self.enabled.get() || self.cache.borrow().len() >= 16 || path.len() > 2048 {
            return Err(failure());
        }
        let source = (self.fetch)(&path)
            .filter(|s| s.len() <= 65536)
            .ok_or_else(failure)?;
        let module = Module::parse(
            Source::from_bytes(&source).with_path(Path::new(&path)),
            None,
            &mut context.borrow_mut(),
        )?;
        self.cache.borrow_mut().insert(path, module.clone());
        Ok(module)
    }
}
impl Realm {
    pub fn module(&mut self, source: &str) -> JsResult<()> {
        if source.len() > 65536 {
            return Err(failure());
        }
        let module = Module::parse(
            Source::from_bytes(source).with_path(Path::new("index.html")),
            None,
            &mut self.cx,
        )?;
        let promise = module.load_link_evaluate(&mut self.cx);
        self.cx.run_jobs()?;
        match promise.state() {
            PromiseState::Fulfilled(_) => Ok(()),
            _ => Err(failure()),
        }
    }
    pub fn seal_modules(&self) {
        self.loader.enabled.set(false);
    }
}
#[cfg(test)]
mod tests {
    use crate::Realm;
    #[test]
    fn relative_import() {
        let mut realm = Realm::with_modules(|path| match path {
            "lib/start.js" => Some("import {n} from './value.js'; export const answer=n+1".into()),
            "lib/value.js" => Some("export const n=41".into()),
            _ => None,
        })
        .unwrap();
        realm
            .module("import {answer} from './lib/start.js';globalThis.x=answer;")
            .unwrap();
        assert_eq!(realm.eval("x").unwrap().as_number(), Some(42.));
    }
    #[test]
    fn missing_or_outside() {
        for spec in [
            "./missing.js",
            "file:///secret",
            "https://example.org/mod.js",
            "../other.js",
        ] {
            let mut realm = Realm::new().unwrap();
            assert!(realm.module(&format!("import '{spec}';")).is_err());
        }
    }
}
