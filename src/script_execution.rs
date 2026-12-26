use std::borrow::Cow;

use crate::{ExecutionScope as DiagramTryCatchScope, private_v8 as v8, v8_script::ScriptCompiler};

const SOURCE_ALLOC_ERR: &str = "source allocation failed";
const FILENAME_ALLOC_ERR: &str = "filename allocation failed";
const MAX_MICROTASK_CHECKPOINTS: usize = 64;

pub struct DiagramRuntimeScript<'a> {
    pub(crate) name: &'static str,
    pub(crate) code: Cow<'a, str>,
}

impl<'a> DiagramRuntimeScript<'a> {
    pub fn borrowed(name: &'static str, code: &'a str) -> Self {
        Self {
            name,
            code: Cow::Borrowed(code),
        }
    }

    pub fn owned(name: &'static str, code: String) -> Self {
        Self {
            name,
            code: Cow::Owned(code),
        }
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    pub fn code(&self) -> &str {
        self.code.as_ref()
    }
}

pub(crate) struct ScriptExecution;

impl ScriptExecution {
    pub(crate) fn evaluate(
        scope: &mut DiagramTryCatchScope<'_, '_, '_, '_>,
        script: &DiagramRuntimeScript<'_>,
    ) -> Result<String, String> {
        let script_code = script.code.as_ref();
        tracing::event!(
            target: "katana_render_runtime::mermaid_classic_capture",
            tracing::Level::TRACE,
            phase = "script",
            name = script.name,
            code = script_code,
        );
        let source = required(v8::String::new(scope, script_code), SOURCE_ALLOC_ERR)?;
        let origin_name = required(v8::String::new(scope, script.name), FILENAME_ALLOC_ERR)?;
        let script = ScriptCompiler::compile_with_origin(scope, source, origin_name)
            .ok_or_else(|| exception_message(scope))?;
        let value = script.run(scope).ok_or_else(|| exception_message(scope))?;
        let resolved = resolve_value(scope, value)?;
        tracing::event!(
            target: "katana_render_runtime::mermaid_classic_capture",
            tracing::Level::TRACE,
            phase = "complete",
        );
        Ok(resolved)
    }
}

fn resolve_value(
    scope: &mut DiagramTryCatchScope<'_, '_, '_, '_>,
    value: v8::Local<v8::Value>,
) -> Result<String, String> {
    let Ok(promise) = v8::Local::<v8::Promise>::try_from(value) else {
        return Ok(value.to_rust_string_lossy(scope));
    };
    drain_microtasks(scope, promise);
    match promise.state() {
        v8::PromiseState::Fulfilled => Ok(promise.result(scope).to_rust_string_lossy(scope)),
        v8::PromiseState::Rejected => Err(promise.result(scope).to_rust_string_lossy(scope)),
        v8::PromiseState::Pending => Err("Diagram render Promise did not settle".to_string()),
    }
}

fn drain_microtasks(
    scope: &mut DiagramTryCatchScope<'_, '_, '_, '_>,
    promise: v8::Local<'_, v8::Promise>,
) {
    for _ in 0..MAX_MICROTASK_CHECKPOINTS {
        scope.as_mut().perform_microtask_checkpoint();
        if promise.state() != v8::PromiseState::Pending {
            return;
        }
    }
}

fn exception_message(scope: &mut DiagramTryCatchScope<'_, '_, '_, '_>) -> String {
    let Some(exception) = scope.exception() else {
        return "unknown V8 exception".to_string();
    };
    exception.to_rust_string_lossy(scope)
}

fn required<T>(value: Option<T>, message: &'static str) -> Result<T, String> {
    value.ok_or_else(|| message.to_string())
}

#[cfg(test)]
#[path = "script_execution_tests.rs"]
mod tests;
