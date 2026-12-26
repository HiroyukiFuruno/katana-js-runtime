use std::mem::MaybeUninit;

use super::{Context, Local, Script, ScriptOrigin, String, scope::PinScope};

const COMPILATION_DETAILS_WORDS: usize = 3;

/* WHY: Mirrors the audited rusty_v8 ScriptCompiler::Source layout used by binding.cc. */
#[repr(C)]
struct Source {
    source_string: usize,
    resource_name: usize,
    resource_line_offset: i32,
    resource_column_offset: i32,
    resource_options: i32,
    source_map_url: usize,
    host_defined_options: usize,
    cached_data: usize,
    consume_cache_task: usize,
    compile_hint_callback: usize,
    compile_hint_callback_data: usize,
    compilation_details: MaybeUninit<[usize; COMPILATION_DETAILS_WORDS]>,
}

#[repr(C)]
struct CachedData {
    data: *const u8,
    length: i32,
    rejected: bool,
    buffer_policy: i32,
}

const COMPILE_OPTIONS: u32 = 1;
const COMPILE_REASON: i32 = 0;

unsafe extern "C" {
    fn v8__ScriptCompiler__CachedData__NEW(data: *const u8, length: i32) -> *mut CachedData;
    fn v8__ScriptCompiler__Source__CONSTRUCT(
        source: *mut MaybeUninit<Source>,
        text: *const String,
        origin: *const ScriptOrigin,
        data: *mut CachedData,
    );
    fn v8__ScriptCompiler__Source__DESTRUCT(source: *mut Source);
    fn v8__ScriptCompiler__Source__GetCachedData(source: *const Source) -> *const CachedData;
    fn v8__ScriptCompiler__Compile(
        context: *const Context,
        source: *mut Source,
        options: u32,
        reason: i32,
    ) -> *const Script;
    fn v8__ScriptCompiler__CachedDataVersionTag() -> u32;
}

struct SourceGuard<'a>(&'a mut MaybeUninit<Source>);

impl Drop for SourceGuard<'_> {
    fn drop(&mut self) {
        /* SAFETY: The guard is only created after construction by V8. */
        unsafe { v8__ScriptCompiler__Source__DESTRUCT(self.0.as_mut_ptr()) };
    }
}

pub(crate) struct ScriptCache;

impl ScriptCache {
    pub(crate) fn version_tag() -> u32 {
        /* SAFETY: The public caller initializes V8 first. */
        unsafe { v8__ScriptCompiler__CachedDataVersionTag() }
    }

    pub(crate) unsafe fn compile<'s>(
        scope: &PinScope<'s, '_>,
        text: Local<'s, String>,
        origin: &ScriptOrigin<'s>,
        cache: &[u8],
    ) -> Option<(Local<'s, Script>, bool)> {
        let size = i32::try_from(cache.len()).ok()?;
        let mut buffer = MaybeUninit::<Source>::uninit();
        /* SAFETY: V8 constructs and owns the Source in this storage. Rust never
        reads or moves its fields, including any uninitialized C++ padding. */
        unsafe {
            let data = v8__ScriptCompiler__CachedData__NEW(cache.as_ptr(), size);
            v8__ScriptCompiler__Source__CONSTRUCT(&mut buffer, &*text, origin, data);
        };
        let source = SourceGuard(&mut buffer);
        /* SAFETY: Caller guarantees the cache is trusted and matches text and origin. */
        let script = unsafe {
            scope.cast_local(|scope| {
                v8__ScriptCompiler__Compile(
                    scope.get_current_context(),
                    source.0.as_mut_ptr(),
                    COMPILE_OPTIONS,
                    COMPILE_REASON,
                )
            })
        }?;
        /* SAFETY: Source owns the cached data until it is dropped. */
        let accepted =
            unsafe { !(*v8__ScriptCompiler__Source__GetCachedData(source.0.as_ptr())).rejected };
        Some((script, accepted))
    }
}

#[cfg(test)]
mod tests;
