#![forbid(unsafe_code)]
use boa_engine::{Context, JsNativeError, JsResult, JsValue, Source};

pub struct Realm {
    cx: Context,
}
impl Realm {
    pub fn new() -> JsResult<Self> {
        let mut cx = Context::builder().can_block(false).build()?;
        let limits = cx.runtime_limits_mut();
        limits.set_loop_iteration_limit(100_000);
        limits.set_recursion_limit(64);
        limits.set_stack_size_limit(4096);
        Ok(Self { cx })
    }
    pub fn eval(&mut self, source: &str) -> JsResult<JsValue> {
        if source.len() > 65536 {
            return Err(JsNativeError::range()
                .with_message("Script too large")
                .into());
        }
        self.cx.eval(Source::from_bytes(source))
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
