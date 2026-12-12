use crate::Realm;
use boa_engine::{Context, JsNativeError, JsResult, JsString, JsValue, NativeFunction, js_string};

type Service = Box<dyn Fn(u8, u8, &str, &str) -> Result<Option<String>, ()>>;
struct Storage(Service);
impl Realm {
    pub fn storage(
        &mut self,
        service: impl Fn(u8, u8, &str, &str) -> Result<Option<String>, ()> + 'static,
    ) -> JsResult<()> {
        self.cx.insert_data(Storage(Box::new(service)));
        self.cx.register_global_builtin_callable(
            js_string!("__storage"),
            4,
            NativeFunction::from_fn_ptr(call),
        )?;
        self.eval(
            r#"
    ((op)=>{
        delete globalThis.__storage;
        const areas=new WeakMap(), secret={};
        class Storage{
            constructor(token,scope){
                if(token!==secret)throw new TypeError();
                areas.set(this,scope);
            }
            get length(){return Number(op(areas.get(this),4,'',''))}
            key(i){return op(areas.get(this),5,String(i>>>0),'')}
            getItem(k){return op(areas.get(this),0,String(k),'')}
            setItem(k,v){op(areas.get(this),1,String(k),String(v))}
            removeItem(k){op(areas.get(this),2,String(k),'')}
            clear(){op(areas.get(this),3,'','')}
        }
        Object.defineProperty(Document.prototype,"cookie",{
            get(){return op(0,6,'','')},
            set(line){op(0,7,'',String(line))}
        });
        Object.defineProperties(globalThis,{
            Storage:{value:Storage},
            localStorage:{value:new Storage(secret,0)},
            sessionStorage:{value:new Storage(secret,1)}
        });
    })(__storage)
    "#,
        )?;
        Ok(())
    }
}
fn call(_: &JsValue, args: &[JsValue], cx: &mut Context) -> JsResult<JsValue> {
    let fail = || JsNativeError::typ().with_message("Invalid storage operation");
    let num = |i: usize| args.get(i).and_then(JsValue::as_number).ok_or_else(fail);
    let text = |i: usize| {
        args.get(i)
            .and_then(JsValue::as_string)
            .filter(|s| s.len() <= 65536)
            .map(|s| s.to_std_string_lossy())
            .ok_or_else(fail)
    };
    let store = cx.get_data::<Storage>().ok_or_else(fail)?;
    let value = (store.0)(num(0)? as u8, num(1)? as u8, &text(2)?, &text(3)?).map_err(|_| {
        JsNativeError::range().with_message("Storage unavailable or quota exceeded")
    })?;
    Ok(value.map_or_else(JsValue::null, |s| JsString::from(s).into()))
}
