use crate::Realm;
use boa_engine::{Context, JsNativeError, JsResult, JsString, JsValue, NativeFunction, js_string};
use std::{cell::RefCell, collections::HashSet};
type Start = Box<dyn Fn(u32, &str, Option<&str>, u16) -> bool>;
struct Requests {
    start: Start,
    last: u32,
    pending: HashSet<u32>,
}
impl Realm {
    pub fn install_fetch(
        &mut self,
        start: impl Fn(u32, &str, Option<&str>, u16) -> bool + 'static,
    ) -> JsResult<()> {
        self.cx.insert_data(RefCell::new(Requests {
            start: Box::new(start),
            last: 0,
            pending: HashSet::new(),
        }));
        self.cx.register_global_builtin_callable(
            js_string!("__fetch"),
            4,
            NativeFunction::from_fn_ptr(call),
        )?;
        self.on_fetch = self.eval(include_str!("fetch.js"))?.as_callable();
        Ok(())
    }
    pub fn fetching(&self) -> bool {
        self.cx
            .get_data::<RefCell<Requests>>()
            .is_some_and(|r| !r.borrow().pending.is_empty())
    }
    pub fn complete_fetch(&mut self, id: u32, status: u16, url: &str, body: &str) -> JsResult<()> {
        let fail = || JsNativeError::typ().with_message("Unexpected fetch reply");
        if !self
            .cx
            .get_data::<RefCell<Requests>>()
            .ok_or_else(fail)?
            .borrow_mut()
            .pending
            .remove(&id)
        {
            return Err(fail().into());
        }
        self.on_fetch.as_ref().ok_or_else(fail)?.call(
            &JsValue::undefined(),
            &[
                id.into(),
                status.into(),
                JsString::from(url).into(),
                JsString::from(body).into(),
            ],
            &mut self.cx,
        )?;
        self.cx.run_jobs()
    }
}
fn call(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let fail = || JsNativeError::typ().with_message("Fetch unavailable");
    let text = |i: usize| {
        args.get(i)
            .and_then(JsValue::as_string)
            .filter(|s| s.len() <= 65536)
            .map(|s| s.to_std_string_lossy())
            .ok_or_else(fail)
    };
    let mut requests = cx
        .get_data::<RefCell<Requests>>()
        .ok_or_else(fail)?
        .borrow_mut();
    if requests.last >= 128 || requests.pending.len() >= 4 {
        return Err(fail().into());
    }
    let id = requests.last + 1;
    let body = text(2)?;
    let post = match text(1)?.as_str() {
        "GET" => None,
        "POST" => Some(body.as_str()),
        _ => return Err(fail().into()),
    };
    let mode = match text(3)?.as_str() {
        "same-origin" => 0,
        "omit" => 2,
        "include" => 4,
        _ => return Err(fail().into()),
    };
    if !(requests.start)(id, &text(0)?, post, mode) {
        return Err(fail().into());
    }
    requests.last = id;
    requests.pending.insert(id);
    Ok(id.into())
}
