#![forbid(unsafe_code)]
use boa_engine::{Context, JsNativeError, JsResult, JsValue, Source};

mod jobs;
use std::{rc::Rc, time::Instant};
pub struct Realm {
    jobs: Rc<jobs::Jobs>,
    cx: Context,
}
impl Realm {
    pub fn new() -> JsResult<Self> {
        let jobs = Rc::new(jobs::Jobs::default());
        let mut cx = Context::builder()
            .can_block(false)
            .job_executor(jobs.clone())
            .build()?;
        jobs::install(&mut cx, jobs.clone())?;
        let limits = cx.runtime_limits_mut();
        limits.set_loop_iteration_limit(100_000);
        limits.set_recursion_limit(64);
        limits.set_stack_size_limit(4096);
        Ok(Self { cx, jobs })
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
    pub fn next_timer(&self) -> Option<Instant> {
        self.jobs.next()
    }
    pub fn tick(&mut self, now: Instant) -> JsResult<bool> {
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
