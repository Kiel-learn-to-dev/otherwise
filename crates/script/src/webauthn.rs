use crate::Realm;
use boa_engine::{Context, JsNativeError, JsResult, JsString, JsValue, NativeFunction, js_string};
use std::{cell::RefCell, collections::HashSet};

type Start = Box<dyn Fn(u32, &str) -> bool>;

struct WebAuthnState {
    start: Start,
    last: u32,
    pending: HashSet<u32>,
}

impl Realm {
    pub fn install_webauthn(
        &mut self,
        start: impl Fn(u32, &str) -> bool + 'static,
    ) -> JsResult<()> {
        self.cx.insert_data(RefCell::new(WebAuthnState {
            start: Box::new(start),
            last: 0,
            pending: HashSet::new(),
        }));
        self.cx.register_global_builtin_callable(
            js_string!("__webauthn"),
            1,
            NativeFunction::from_fn_ptr(call),
        )?;
        self.on_webauthn = self.eval(include_str!("webauthn.js"))?.as_callable();
        Ok(())
    }

    pub fn webauthn_pending(&self) -> bool {
        self.cx
            .get_data::<RefCell<WebAuthnState>>()
            .is_some_and(|w| !w.borrow().pending.is_empty())
    }

    pub fn complete_webauthn(&mut self, id: u32, ok: bool, payload: &str) -> JsResult<()> {
        let fail = || JsNativeError::typ().with_message("Unexpected WebAuthn reply");
        if !self
            .cx
            .get_data::<RefCell<WebAuthnState>>()
            .ok_or_else(fail)?
            .borrow_mut()
            .pending
            .remove(&id)
        {
            return Err(fail().into());
        }
        self.on_webauthn.as_ref().ok_or_else(fail)?.call(
            &JsValue::undefined(),
            &[id.into(), ok.into(), JsString::from(payload).into()],
            &mut self.cx,
        )?;
        self.cx.run_jobs()
    }
}

fn call(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let fail = || JsNativeError::typ().with_message("WebAuthn unavailable");
    let req = args
        .first()
        .and_then(JsValue::as_string)
        .filter(|s| s.len() <= 16000)
        .map(|s| s.to_std_string_lossy())
        .ok_or_else(fail)?;
    let mut state = cx
        .get_data::<RefCell<WebAuthnState>>()
        .ok_or_else(fail)?
        .borrow_mut();
    if state.last >= 16 || !state.pending.is_empty() {
        return Err(fail().into());
    }
    let id = state.last + 1;
    if !(state.start)(id, &req) {
        return Err(fail().into());
    }
    state.last = id;
    state.pending.insert(id);
    Ok(id.into())
}
