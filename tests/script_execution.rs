use katana_js_runtime::{DiagramRuntimeScript, JsRuntime};

#[test]
fn scripts_share_one_context_and_resolve_a_promise() -> Result<(), String> {
    let output = JsRuntime::with_context(|scope| {
        JsRuntime::evaluate(
            scope,
            &DiagramRuntimeScript::borrowed("setup.js", "globalThis.label = 'rendered'"),
        )?;
        JsRuntime::evaluate(
            scope,
            &DiagramRuntimeScript::borrowed("draw.js", "Promise.resolve(label)"),
        )
    })?;
    assert_eq!(output, "rendered");
    Ok(())
}

#[test]
fn resolves_synchronous_wasm_and_does_not_carry_globals_to_another_context() -> Result<(), String> {
    let result = JsRuntime::with_context(|scope| {
        JsRuntime::evaluate(
            scope,
            &DiagramRuntimeScript::borrowed(
                "wasm.js",
                concat!(
                    "globalThis.module = new WebAssembly.Module(new Uint8Array([0,97,115,109,1,0,0,0])); ",
                    "const instance = new WebAssembly.Instance(globalThis.module); ",
                    "Promise.resolve(instance instanceof WebAssembly.Instance ? 'valid' : 'invalid')",
                ),
            ),
        )
    })?;
    assert_eq!(result, "valid");

    let isolated = JsRuntime::with_context(|scope| {
        JsRuntime::evaluate(
            scope,
            &DiagramRuntimeScript::borrowed("isolated.js", "typeof globalThis.module"),
        )
    })?;
    assert_eq!(isolated, "undefined");
    Ok(())
}

#[test]
fn preserves_compile_exception_and_promise_errors() {
    let evaluate = |source| {
        JsRuntime::with_context(|scope| {
            JsRuntime::evaluate(scope, &DiagramRuntimeScript::borrowed("error.js", source))
        })
    };

    assert!(matches!(evaluate("}"), Err(message) if !message.is_empty()));
    assert_eq!(evaluate("throw null"), Err("null".to_owned()));
    assert!(matches!(
        evaluate("Promise.reject(new Error('rejected'))"),
        Err(message) if message.contains("rejected")
    ));
    assert_eq!(
        evaluate("new Promise(() => {})"),
        Err("Diagram render Promise did not settle".to_owned()),
    );
}
