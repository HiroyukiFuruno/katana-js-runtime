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
    pub fn initialize() {
        V8_INIT.get_or_init(|| {
            #[cfg(target_os = "macos")]
            let platform = {
                // WHY: macOSでは背景プールを持たせず、HTML初回表示で使う常駐メモリを抑える。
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
        script_execution::evaluate(scope, script)
    }
}
