pub(crate) struct ScriptCompiler;

impl ScriptCompiler {
    pub(crate) unsafe fn compile_with_trusted_cache<'scope>(
        scope: &mut v8::PinScope<'scope, '_>,
        source: v8::Local<'scope, v8::String>,
        origin_name: v8::Local<'scope, v8::String>,
        cache: &[u8],
    ) -> Option<(v8::Local<'scope, v8::Script>, bool)> {
        let origin = Self::origin(scope, origin_name);
        /* SAFETY: The caller guarantees the trusted cache contract. */
        unsafe { v8::script_cache::ScriptCache::compile(scope, source, &origin, cache) }
    }

    pub(crate) fn compile_with_origin<'scope>(
        scope: &mut v8::PinScope<'scope, '_>,
        source: v8::Local<'scope, v8::String>,
        origin_name: v8::Local<'scope, v8::String>,
    ) -> Option<v8::Local<'scope, v8::Script>> {
        let origin = Self::origin(scope, origin_name);
        v8::Script::compile(scope, source, Some(&origin))
    }

    fn origin<'scope>(
        scope: &mut v8::PinScope<'scope, '_>,
        origin_name: v8::Local<'scope, v8::String>,
    ) -> v8::ScriptOrigin<'scope> {
        v8::ScriptOrigin::new(
            scope,
            origin_name.into(),
            0,
            0,
            false,
            0,
            Some(origin_name.into()),
            false,
            false,
            false,
            None,
        )
    }
}

use crate::private_v8 as v8;
