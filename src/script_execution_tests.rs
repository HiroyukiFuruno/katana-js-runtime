use std::{
    collections::BTreeMap,
    sync::{Mutex, mpsc},
};

use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Metadata, Subscriber};

use crate::JsRuntime;
use crate::private_v8 as v8;

use super::{DiagramRuntimeScript, exception_message, required};

const CAPTURE_TARGET: &str = "katana_render_runtime::mermaid_classic_capture";
static EVALUATION_TRACE: Mutex<()> = Mutex::new(());

#[test]
fn emits_original_script_bytes_and_completion_for_an_owned_script() -> Result<(), String> {
    let _guard = EVALUATION_TRACE
        .lock()
        .expect("script evaluation test lock");
    let script = DiagramRuntimeScript::owned("capture.js", "diagramValue + 1".to_owned());
    let (sender, events) = mpsc::channel();
    let output = tracing::subscriber::with_default(CaptureSubscriber(sender), || {
        JsRuntime::with_context(|scope| {
            let source = v8::String::new(scope, "globalThis.diagramValue = 41")
                .ok_or("failed to allocate the initial JavaScript source")?;
            let name =
                v8::String::new(scope, "setup.js").ok_or("failed to allocate the source name")?;
            let setup = JsRuntime::compile_with_origin(scope, source, name)
                .ok_or("failed to compile the setup JavaScript")?;
            setup.run(scope).ok_or("failed to initialize the context")?;
            JsRuntime::evaluate(scope, &script)
        })
    })?;

    assert_eq!(output, "42");
    let expected = [
        BTreeMap::from([
            ("phase", "script".to_owned()),
            ("name", script.name().to_owned()),
            ("code", script.code().to_owned()),
        ]),
        BTreeMap::from([("phase", "complete".to_owned())]),
    ];
    assert_eq!(events.try_iter().collect::<Vec<_>>(), expected);
    Ok(())
}

struct CaptureSubscriber(mpsc::Sender<BTreeMap<&'static str, String>>);

impl Subscriber for CaptureSubscriber {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.target() == CAPTURE_TARGET && metadata.is_event()
    }

    fn new_span(&self, _attributes: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }

    fn record(&self, _span: &Id, _record: &Record<'_>) {}
    fn record_follows_from(&self, _span: &Id, _follows: &Id) {}
    fn enter(&self, _span: &Id) {}
    fn exit(&self, _span: &Id) {}

    fn event(&self, event: &Event<'_>) {
        assert_eq!(*event.metadata().level(), tracing::Level::TRACE);
        let mut fields = CapturedFields::default();
        event.record(&mut fields);
        self.0.send(fields.0).expect("capture receiver available");
    }
}

#[derive(Default)]
struct CapturedFields(BTreeMap<&'static str, String>);

impl Visit for CapturedFields {
    fn record_str(&mut self, field: &Field, value: &str) {
        assert!(self.0.insert(field.name(), value.to_owned()).is_none());
    }

    fn record_debug(&mut self, field: &Field, _: &dyn std::fmt::Debug) {
        panic!("expected a typed string for field {}", field.name());
    }
}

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
    /* WHY: subscriberの切替中に別ケースから同じtracing callsiteを実行しない。 */
    let _guard = EVALUATION_TRACE
        .lock()
        .expect("script evaluation test lock");
    JsRuntime::with_context(|scope| {
        let mut rendered = String::new();
        for script in scripts {
            rendered = JsRuntime::evaluate(scope, script)?;
        }
        Ok(rendered)
    })
}
