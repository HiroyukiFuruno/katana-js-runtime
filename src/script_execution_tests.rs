use crate::JsRuntime;

use super::{DiagramRuntimeScript, exception_message, required};

#[test]
fn renders_plain_script_value() {
    let output = render(&[DiagramRuntimeScript::borrowed("plain.js", "'ok'")]);
    assert!(output.as_ref().is_ok_and(|it| it == "ok"));
}

#[test]
fn renders_fulfilled_and_pending_promise_values() {
    let fulfilled = render(&[DiagramRuntimeScript::borrowed(
        "promise.js",
        "Promise.resolve('done')",
    )]);
    let pending = render(&[DiagramRuntimeScript::borrowed(
        "pending.js",
        "new Promise(() => {})",
    )]);

    assert!(fulfilled.as_ref().is_ok_and(|it| it == "done"));
    assert!(matches!(pending, Err(message) if message.contains("did not settle")));
}

#[test]
fn returns_compile_and_rejected_promise_errors_with_messages() {
    assert_runtime_error("bad.js", "}", |it| !it.is_empty());
    assert_runtime_error("reject.js", "Promise.reject(new Error('rejected'))", |it| {
        it.contains("rejected")
    });
}

#[test]
fn returns_thrown_primitive_errors_with_messages() {
    assert_runtime_error("throw.js", "throw 'plain failure'", |it| {
        it.contains("plain failure")
    });
    assert_runtime_error("throw-null.js", "throw null", |it| it == "null");
}

#[test]
fn returns_thrown_object_errors_with_messages() {
    assert_runtime_error(
        "throw-same-stack.js",
        "throw { toString() { return 'same'; }, stack: 'same' }",
        |it| it == "same",
    );
    assert_runtime_error(
        "throw-without-stack.js",
        "throw { toString() { return 'without stack'; } }",
        |it| it == "without stack",
    );
}

fn assert_runtime_error(
    script_name: &'static str,
    script: &'static str,
    matches_error: impl FnOnce(&str) -> bool,
) {
    let output = render(&[DiagramRuntimeScript::borrowed(script_name, script)]);

    assert!(matches!(output, Err(message) if matches_error(&message)));
}

#[test]
fn exception_message_reports_empty_try_catch() {
    let _ = render(&[DiagramRuntimeScript::borrowed("init.js", "'ok'")]);
    JsRuntime::with_context(|scope| {
        assert_eq!(exception_message(scope), "unknown V8 exception");
    });
}

#[test]
fn allocation_helper_is_error_first() {
    let missing = required::<()>(None, "missing value");

    assert!(matches!(missing, Err(message) if message == "missing value"));
    assert!(required(Some("ok"), "missing").is_ok());
}

fn render(scripts: &[DiagramRuntimeScript<'_>]) -> Result<String, String> {
    JsRuntime::with_context(|scope| {
        let mut rendered = String::new();
        for script in scripts {
            rendered = JsRuntime::evaluate(scope, script)?;
        }
        Ok(rendered)
    })
}
