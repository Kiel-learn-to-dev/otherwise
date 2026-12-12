use boa_engine::{
    Context, JsNativeError, JsObject, JsResult, JsValue, NativeFunction,
    job::{Job, JobExecutor, PromiseJob},
    js_string,
};
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, VecDeque},
    rc::Rc,
    time::{Duration, Instant},
};

enum Microtask {
    Promise(PromiseJob),
    Async(boa_engine::job::NativeAsyncJob),
    Callback(JsObject),
}
#[derive(Default)]
pub struct Jobs {
    pending: RefCell<VecDeque<Microtask>>,
    timers: RefCell<BTreeMap<(Instant, u32), JsObject>>,
    serial: Cell<u32>,
    failed: Cell<bool>,
}
impl Jobs {
    fn queue(&self, job: Microtask) {
        let mut q = self.pending.borrow_mut();
        if q.len() >= 1024 {
            self.failed.set(true);
        } else {
            q.push_back(job);
        }
    }
    pub fn next(&self) -> Option<Instant> {
        self.timers.borrow().first_key_value().map(|(k, _)| k.0)
    }
    pub fn tick(&self, cx: &mut Context, now: Instant) -> JsResult<bool> {
        if self.failed.get() {
            return Err(limit());
        }
        if self.next().is_none_or(|at| at > now) {
            return Ok(false);
        }
        let job = self.timers.borrow_mut().pop_first();
        if let Some((_, callback)) = job {
            let result = callback.call(&JsValue::undefined(), &[], cx);
            cx.run_jobs()?;
            result?;
        }
        Ok(true)
    }
}
fn limit() -> boa_engine::JsError {
    JsNativeError::range()
        .with_message("Job budget exceeded")
        .into()
}
impl JobExecutor for Jobs {
    fn enqueue_job(self: Rc<Self>, job: Job, _: &mut Context) {
        match job {
            Job::AsyncJob(j) => self.queue(Microtask::Async(j)),
            Job::PromiseJob(p) => self.queue(Microtask::Promise(p)),
            _ => self.failed.set(true),
        }
    }
    fn run_jobs(self: Rc<Self>, cx: &mut Context) -> JsResult<()> {
        let mut left = 1024;
        loop {
            if self.failed.get() {
                return Err(limit());
            }
            let Some(job) = self.pending.borrow_mut().pop_front() else {
                return Ok(());
            };
            if left == 0 {
                self.failed.set(true);
                return Err(limit());
            }
            left -= 1;
            match job {
                Microtask::Async(j) => {
                    let cell = RefCell::new(&mut *cx);
                    let mut task = j.call(&cell);
                    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
                    match std::pin::Pin::new(&mut task).poll(&mut context) {
                        std::task::Poll::Ready(result) => {
                            result?;
                        }
                        std::task::Poll::Pending => return Err(limit()),
                    }
                }
                Microtask::Promise(p) => {
                    p.call(cx)?;
                }
                Microtask::Callback(f) => {
                    f.call(&JsValue::undefined(), &[], cx)?;
                }
            }
        }
    }
}
fn callback(args: &[JsValue]) -> JsResult<JsObject> {
    args.first().and_then(JsValue::as_callable).ok_or_else(|| {
        JsNativeError::typ()
            .with_message("Expected callback")
            .into()
    })
}
fn jobs(cx: &Context) -> JsResult<&Jobs> {
    cx.get_data::<Rc<Jobs>>().map(Rc::as_ref).ok_or_else(limit)
}
pub fn install(cx: &mut Context, jobs_rc: Rc<Jobs>) -> JsResult<()> {
    cx.insert_data(jobs_rc);
    cx.register_global_builtin_callable(
        js_string!("queueMicrotask"),
        1,
        NativeFunction::from_fn_ptr(|_, args, cx| {
            jobs(cx)?.queue(Microtask::Callback(callback(args)?));
            Ok(JsValue::undefined())
        }),
    )?;
    cx.register_global_builtin_callable(
        js_string!("setTimeout"),
        2,
        NativeFunction::from_fn_ptr(|_, args, cx| {
            let f = callback(args)?;
            let delay = args
                .get(1)
                .map(|v| v.to_number(cx))
                .transpose()?
                .unwrap_or(0.)
                .clamp(0., 2147483647.) as u64;
            let jobs = jobs(cx)?;
            let id = jobs.serial.get().checked_add(1).ok_or_else(limit)?;
            jobs.serial.set(id);
            let mut timers = jobs.timers.borrow_mut();
            if timers.len() >= 256 {
                return Err(limit());
            }
            timers.insert((Instant::now() + Duration::from_millis(delay), id), f);
            Ok(id.into())
        }),
    )?;
    cx.register_global_builtin_callable(
        js_string!("clearTimeout"),
        1,
        NativeFunction::from_fn_ptr(|_, args, cx| {
            if let Some(arg) = args.first() {
                let id = arg.to_u32(cx)?;
                jobs(cx)?.timers.borrow_mut().retain(|(_, n), _| *n != id);
            }
            Ok(JsValue::undefined())
        }),
    )?;
    Ok(())
}
