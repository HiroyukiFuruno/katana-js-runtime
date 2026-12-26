use std::ffi::c_void;
use std::ptr::NonNull;

use super::{CachedData, Local, Script};
use crate::{JsRuntime, private_v8 as v8};

unsafe extern "C" {
    fn v8__Script__GetUnboundScript(script: *const Script) -> *const c_void;
    fn v8__UnboundScript__CreateCodeCache(script: *const c_void) -> *mut CachedData;
    fn v8__ScriptCompiler__CachedData__DELETE(data: *mut CachedData);
}

fn generate_cache(script: Local<'_, Script>) -> Option<Vec<u8>> {
    /* SAFETY: V8 returns compilation data owned by the caller for this live script. */
    let cache = unsafe {
        NonNull::new(v8__UnboundScript__CreateCodeCache(
            v8__Script__GetUnboundScript(&*script),
        ))
    }?;
    /* SAFETY: The bytes remain readable until the generated cache is deleted. */
    let bytes = unsafe {
        let data = cache.as_ref();
        usize::try_from(data.length)
            .ok()
            .filter(|length| *length > 0 && !data.data.is_null())
            .map(|length| std::slice::from_raw_parts(data.data, length).to_vec())
    };
    /* SAFETY: This is the owned result of CreateCodeCache and is deleted once. */
    unsafe { v8__ScriptCompiler__CachedData__DELETE(cache.as_ptr()) };
    bytes
}

#[test]
fn trusted_cache_executes_the_fixed_source_in_another_isolate() -> Result<(), &'static str> {
    const SOURCE: &str = "40 + 2";
    const ORIGIN: &str = "bootstrap-cache-test.js";
    let version = JsRuntime::cached_data_version_tag();
    let cache = JsRuntime::with_context(|scope| {
        let source = v8::String::new(scope, SOURCE)?;
        let origin = v8::String::new(scope, ORIGIN)?;
        generate_cache(JsRuntime::compile_with_origin(scope, source, origin)?)
    })
    .ok_or("failed to generate a code cache")?;

    JsRuntime::with_context(|scope| {
        assert_eq!(JsRuntime::cached_data_version_tag(), version);
        let source = v8::String::new(scope, SOURCE).ok_or("missing script source")?;
        let origin = v8::String::new(scope, ORIGIN).ok_or("missing script origin")?;
        /* SAFETY: This cache was generated above from the exact source and origin. */
        let (script, accepted) =
            unsafe { JsRuntime::compile_with_trusted_cache(scope, source, origin, &cache) }
                .ok_or("failed to compile the cached script")?;
        assert!(accepted);
        let value = script.run(scope).ok_or("failed to execute the script")?;
        assert_eq!(value.to_rust_string_lossy(scope), "42");
        Ok(())
    })
}
