extern crate temporal_capi;

#[rustfmt::skip]
#[path = "../vendor/private-v8/src/mod.rs"]
pub mod private_v8;

mod script_execution;
mod v8_script;

use std::sync::OnceLock;

pub use script_execution::DiagramRuntimeScript;

static V8_INIT: OnceLock<()> = OnceLock::new();

/// 捕捉した例外を読みながら、呼び出し側が同じコンテキストで JS を実行するためのスコープ。
pub type ExecutionScope<'pin, 'scope, 'object, 'isolate> = private_v8::PinnedRef<
    'pin,
    private_v8::TryCatch<'scope, 'object, private_v8::HandleScope<'isolate>>,
>;

pub struct JsRuntime;

impl JsRuntime {
    /// 実行中の V8 が受理できるコードキャッシュの互換性タグを返す。
    pub fn cached_data_version_tag() -> u32 {
        Self::initialize();
        private_v8::script_cache::ScriptCache::version_tag()
    }

    /// 信頼済みの固定スクリプト用キャッシュを使ってコンパイルする。
    /// 戻り値の bool は V8 がキャッシュを受理したかを示す。
    ///
    /// # Safety
    /// `cache` は信頼できる生成過程で作られた V8 コードキャッシュであり、
    /// `source` とこの API の `origin_name` および origin 設定に正確に対応しなければならない。
    /// 現在の V8 の互換性タグを検証し、生成時と互換性のある実行環境で使用すること。
    /// 外部入力や改変可能なデータを渡してはならない。互換性タグの一致だけでは信頼性を保証しない。
    pub unsafe fn compile_with_trusted_cache<'scope>(
        scope: &mut private_v8::PinScope<'scope, '_>,
        source: private_v8::Local<'scope, private_v8::String>,
        origin_name: private_v8::Local<'scope, private_v8::String>,
        cache: &[u8],
    ) -> Option<(private_v8::Local<'scope, private_v8::Script>, bool)> {
        /* SAFETY: The caller guarantees the documented cache contract. */
        unsafe {
            v8_script::ScriptCompiler::compile_with_trusted_cache(scope, source, origin_name, cache)
        }
    }

    pub fn initialize() {
        V8_INIT.get_or_init(|| {
            #[cfg(target_os = "macos")]
            let platform = {
                /* WHY: macOSでは背景プールを持たせず、HTML初回表示で使う常駐メモリを抑える。 */
                private_v8::V8::configure_single_threaded();
                private_v8::Platform::new_single_threaded().make_shared()
            };

            #[cfg(not(target_os = "macos"))]
            let platform = private_v8::Platform::new(0, false).make_shared();

            private_v8::V8::initialize_platform(platform);
            private_v8::V8::initialize();
        });
    }

    pub fn compile_with_origin<'scope>(
        scope: &mut private_v8::PinScope<'scope, '_>,
        source: private_v8::Local<'scope, private_v8::String>,
        origin_name: private_v8::Local<'scope, private_v8::String>,
    ) -> Option<private_v8::Local<'scope, private_v8::Script>> {
        v8_script::ScriptCompiler::compile_with_origin(scope, source, origin_name)
    }

    /// 独立した V8 コンテキストを作り、呼び出し側によるホスト関数の登録と実行を同一スコープで行う。
    pub fn with_context<R>(
        execute: impl for<'pin, 'scope, 'object, 'isolate> FnOnce(
            &mut ExecutionScope<'pin, 'scope, 'object, 'isolate>,
        ) -> R,
    ) -> R {
        Self::initialize();
        use private_v8 as v8;
        let mut isolate = v8::Isolate::new(Default::default());
        v8::scope!(let handle_scope, &mut isolate);
        let context = v8::Context::new(handle_scope, Default::default());
        let context_scope = &mut v8::ContextScope::new(handle_scope, context);
        v8::tc_scope!(let scope, &mut **context_scope);
        execute(scope)
    }

    /// スクリプトを評価し、戻り値が Promise の場合は解決結果またはエラーを返す。
    pub fn evaluate(
        scope: &mut ExecutionScope<'_, '_, '_, '_>,
        script: &DiagramRuntimeScript<'_>,
    ) -> Result<String, String> {
        script_execution::ScriptExecution::evaluate(scope, script)
    }
}
