#![forbid(unsafe_code)]
use boa_engine::{Context, JsNativeError, JsResult, JsValue, Source};

mod crypto;
mod fetch;
mod jobs;
mod media;
use std::{rc::Rc, time::Instant};
pub struct Realm {
    jobs: Rc<jobs::Jobs>,
    cx: Context,
    loader: Rc<modules::Loader>,
    sweep: Option<boa_engine::JsObject>,
    on_fetch: Option<boa_engine::JsObject>,
    on_webauthn: Option<boa_engine::JsObject>,
}
/// True when the engine stopped a script for a resource limit (runaway loop, deep
/// recursion). Ordinary thrown exceptions are not fatal to the page.
pub fn is_fatal(error: &boa_engine::JsError) -> bool {
    error.as_engine().is_some()
}

impl Realm {
    pub fn new() -> JsResult<Self> {
        Self::with_modules(|_| None)
    }
    pub fn with_modules(fetch: impl Fn(&str) -> Option<String> + 'static) -> JsResult<Self> {
        let loader = Rc::new(modules::Loader::new(Box::new(fetch)));
        let jobs = Rc::new(jobs::Jobs::default());
        let mut cx = Context::builder()
            .can_block(false)
            .module_loader(loader.clone())
            .job_executor(jobs.clone())
            .build()?;
        jobs::install(&mut cx, jobs.clone())?;
        crypto::install(&mut cx)?;
        media::install(&mut cx)?;
        let limits = cx.runtime_limits_mut();
        limits.set_loop_iteration_limit(100_000);
        limits.set_recursion_limit(64);
        limits.set_stack_size_limit(4096);
        Ok(Self {
            cx,
            jobs,
            loader,
            sweep: None,
            on_fetch: None,
            on_webauthn: None,
        })
    }
    pub fn eval(&mut self, source: &str) -> JsResult<JsValue> {
        if source.len() > 65536 {
            return Err(JsNativeError::range()
                .with_message("Script too large")
                .into());
        }
        let result = self.cx.eval(Source::from_bytes(source));
        self.cx.run_jobs()?;
        result
    }
    pub fn media_active(&self) -> bool {
        media::any_active(&self.cx)
    }
    pub fn next_timer(&self) -> Option<Instant> {
        let timer = self.jobs.next();
        if self.media_active() {
            let media_tick = Instant::now() + std::time::Duration::from_millis(50);
            Some(timer.map_or(media_tick, |t| t.min(media_tick)))
        } else {
            timer
        }
    }
    pub fn tick(&mut self, now: Instant) -> JsResult<bool> {
        media::advance_all(&self.cx, now);
        self.jobs.tick(&mut self.cx, now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_realms() {
        let mut a = Realm::new().unwrap();
        let mut b = Realm::new().unwrap();
        assert_eq!(
            a.eval("let tên = 'Bến đò'; tên + (6 * 7)")
                .unwrap()
                .as_string()
                .unwrap()
                .to_std_string_lossy(),
            "Bến đò42"
        );
        assert!(b.eval("tên").is_err());
        assert!(b.eval("throw Error('no')").is_err());
    }
    #[test]
    fn limits() {
        let mut r = Realm::new().unwrap();
        assert!(!r.cx.can_block());
        assert!(r.eval("for (;;) {}").is_err());
        assert!(r.eval("function f(){ return 1+f() } f()").is_err());
        assert!(r.eval(&" ".repeat(65537)).is_err());
    }
}

#[cfg(test)]
mod scheduling {
    use super::*;
    use std::time::{Duration, Instant};
    #[test]
    fn checkpoints() {
        let mut r = Realm::new().unwrap();
        r.eval("let log=''; const dead=setTimeout(()=>log+='bad',0);clearTimeout(dead);setTimeout(()=>{log+='t';Promise.resolve().then(()=>log+='p')},1);setTimeout(()=>log+='u',2);Promise.resolve().then(()=>{log+='a';queueMicrotask(()=>log+='c')});queueMicrotask(()=>log+='b');").unwrap();
        assert_eq!(
            r.eval("log")
                .unwrap()
                .as_string()
                .unwrap()
                .to_std_string_lossy(),
            "abc"
        );
        let now = Instant::now() + Duration::from_secs(1);
        assert!(r.tick(now).unwrap());
        assert!(r.tick(now).unwrap());
        assert!(!r.tick(now).unwrap());
        assert_eq!(
            r.eval("log")
                .unwrap()
                .as_string()
                .unwrap()
                .to_std_string_lossy(),
            "abctpu"
        );
    }
    #[test]
    fn starvation_is_bounded() {
        let mut r = Realm::new().unwrap();
        assert!(
            r.eval("function forever(){Promise.resolve().then(forever)}forever()")
                .is_err()
        );
    }
}
mod dom;

#[cfg(test)]
mod events {
    use super::*;
    #[test]
    fn dispatch_and_remove() {
        let mut r = Realm::new().unwrap();
        r.attach(engine::parse("<p>n</p>").unwrap()).unwrap();
        let result=r.eval("let count=0;const p=document.querySelector('p');const add=e=>{if(e.target===p)count++};p.addEventListener('ping',add);p.addEventListener('ping',add);p.dispatchEvent(new Event('ping'));p.removeEventListener('ping',add);p.dispatchEvent(new Event('ping'));count").unwrap();
        assert_eq!(result.as_number(), Some(1.));
    }
    #[test]
    fn cycles_and_live_roots() {
        let mut r = Realm::new().unwrap();
        r.attach(engine::parse("<p>n</p>").unwrap()).unwrap();
        r.eval("let held=document.createElement('span');held.textContent='giữ';(()=>{let n=document.createElement('p'); n.addEventListener('ping',()=>n.id);document.body.appendChild(n);n.remove()})();").unwrap();
        assert_eq!(r.collect_detached().unwrap(), 1);
        assert_eq!(
            r.eval("held.textContent")
                .unwrap()
                .as_string()
                .unwrap()
                .to_std_string_lossy(),
            "giữ"
        );
        r.eval("held=null").unwrap();
        assert_eq!(r.collect_detached().unwrap(), 2);
    }
}
mod modules;
mod storage;
mod webauthn;
