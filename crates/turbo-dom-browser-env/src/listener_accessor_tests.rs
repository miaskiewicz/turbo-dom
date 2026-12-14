//! Host-internals listener accessor (`host_internals::listeners_for` /
//! `listeners_summary`): the binding already tracks every `addEventListener` per (node, type)
//! for real dispatch; these read that table back for an embedder (turbo-surf's affordance
//! scan) as `ListenerInfo { event_type, capture, passive, once }` — no callback identity,
//! handle or source, and nothing page JS can reach. Each case drives real page script and
//! asserts the host-side view.
use super::*;
use crate::host_internals::{self as host, ListenerInfo, ListenerSource};

/// Install `html` into a fresh browsing-context document, run `body`, then reset.
fn with_page(html: &str, body: impl FnOnce(&mut v8::PinScope)) {
    super::tests::init_v8();
    let isolate = &mut super::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_with_html_checked(scope, html);
    body(scope);
    reset();
}

fn eval<'s>(scope: &mut v8::PinScope<'s, '_>, source: &str) -> v8::Local<'s, v8::Value> {
    let code = v8::String::new(scope, source).unwrap();
    v8::Script::compile(scope, code, None)
        .unwrap()
        .run(scope)
        .unwrap()
}

fn object<'s>(scope: &mut v8::PinScope<'s, '_>, source: &str) -> v8::Local<'s, v8::Object> {
    v8::Local::<v8::Object>::try_from(eval(scope, source)).unwrap()
}

fn info(event_type: &str, capture: bool, passive: bool, once: bool) -> ListenerInfo {
    ListenerInfo {
        event_type: event_type.to_owned(),
        capture,
        passive,
        once,
        // A genuine addEventListener registration.
        source: ListenerSource::AddEventListener,
    }
}

/// A JS-property-assigned `on*` handler (`el.onclick = fn`) with no content attribute behind it.
fn prop(event_type: &str) -> ListenerInfo {
    ListenerInfo {
        event_type: event_type.to_owned(),
        capture: false,
        passive: false,
        once: false,
        source: ListenerSource::Property,
    }
}

/// Each `addEventListener` flavour is reflected with the right flags, and a node with no
/// listener reports nothing.
#[test]
fn listeners_for_reflects_every_flag() {
    with_page(
        "<!doctype html><button id=b></button><span id=s></span>",
        |scope| {
            let button = object(scope, "globalThis.b = document.getElementById('b')");
            eval(
                scope,
                "b.addEventListener('click', () => {});\
             b.addEventListener('keydown', () => {}, {capture: true});\
             b.addEventListener('scroll', () => {}, {passive: true});\
             b.addEventListener('pointerup', () => {}, {once: true});",
            );
            let handle = host::handle_of(scope, button).unwrap();
            assert_eq!(
                host::listeners_for(handle),
                vec![
                    info("click", false, false, false),
                    info("keydown", true, false, false),
                    info("pointerup", false, false, true),
                    info("scroll", false, true, false),
                ],
                "sorted by event type; each flag reported from the registration"
            );

            // A node that never registered a listener reports an empty vec.
            let span = object(scope, "document.getElementById('s')");
            let span_handle = host::handle_of(scope, span).unwrap();
            assert!(host::listeners_for(span_handle).is_empty());
        },
    );
}

/// Multiple listeners of the same type each yield an entry, so the caller can count them; and
/// a `ListenerInfo` exposes ONLY the four fields (no callback/id/node/signal reachable).
#[test]
fn listeners_for_counts_duplicates_and_hides_identity() {
    with_page("<!doctype html><div id=d></div>", |scope| {
        let div = object(scope, "globalThis.d = document.getElementById('d')");
        // Two distinct callbacks of the same type, one bubble one capture, plus a third type.
        eval(
            scope,
            "d.addEventListener('click', function one(){});\
             d.addEventListener('click', function two(){}, true);\
             d.addEventListener('input', () => {});",
        );
        let handle = host::handle_of(scope, div).unwrap();
        let listeners = host::listeners_for(handle);
        assert_eq!(listeners.len(), 3, "three listeners total");
        assert_eq!(
            listeners.iter().filter(|l| l.event_type == "click").count(),
            2,
            "both click listeners counted"
        );
        // Destructuring binds exactly the public fields — any other field would be a compile
        // error (and `..` is forbidden by the exhaustive match), so this is the behavioural
        // restatement of the no-leak guarantee: nothing but these is reachable.
        let ListenerInfo {
            event_type,
            capture,
            passive,
            once,
            source,
        } = listeners[0].clone();
        assert_eq!(
            (event_type, capture, passive, once, source),
            (
                "click".to_owned(),
                false,
                false,
                false,
                ListenerSource::AddEventListener
            )
        );
    });
}

/// A removed listener (removeEventListener) and a once-listener that has already fired are
/// both excluded, because the binding marks them `removed`.
#[test]
fn removed_and_fired_once_listeners_are_excluded() {
    with_page("<!doctype html><div id=d></div>", |scope| {
        let div = object(scope, "globalThis.d = document.getElementById('d')");
        // removeEventListener marks the matching listener removed.
        eval(
            scope,
            "globalThis.kept = () => {}; globalThis.gone = () => {};\
             d.addEventListener('click', kept);\
             d.addEventListener('click', gone);\
             d.removeEventListener('click', gone);",
        );
        let handle = host::handle_of(scope, div).unwrap();
        assert_eq!(
            host::listeners_for(handle),
            vec![info("click", false, false, false)],
            "only the kept listener survives removeEventListener"
        );

        // A {once:true} listener is present before it fires, gone after a dispatch fires it.
        eval(
            scope,
            "d.addEventListener('focus', () => {}, {once: true});",
        );
        assert_eq!(
            host::listeners_for(handle),
            vec![
                info("click", false, false, false),
                info("focus", false, false, true),
            ],
            "the once listener is listed before firing"
        );
        eval(scope, "d.dispatchEvent(new Event('focus'));");
        assert_eq!(
            host::listeners_for(handle),
            vec![info("click", false, false, false)],
            "a fired once listener is excluded"
        );
    });
}

/// `listeners_summary` groups live listeners by handle: each node appears under its own
/// handle, and a node whose only listener was removed does not appear at all.
#[test]
fn summary_groups_by_handle() {
    with_page(
        "<!doctype html><div id=a></div><div id=b></div><div id=c></div>",
        |scope| {
            let a = object(scope, "globalThis.a = document.getElementById('a')");
            let b = object(scope, "globalThis.b = document.getElementById('b')");
            let c = object(scope, "globalThis.c = document.getElementById('c')");
            eval(
                scope,
                "a.addEventListener('click', () => {});\
                 a.addEventListener('keyup', () => {}, {capture: true});\
                 b.addEventListener('scroll', () => {}, {passive: true});\
                 globalThis.f = () => {}; c.addEventListener('drop', f); c.removeEventListener('drop', f);",
            );
            let a_handle = host::handle_of(scope, a).unwrap();
            let b_handle = host::handle_of(scope, b).unwrap();
            let c_handle = host::handle_of(scope, c).unwrap();

            let summary = host::listeners_summary();
            assert_eq!(
                summary.get(&a_handle),
                Some(&vec![
                    info("click", false, false, false),
                    info("keyup", true, false, false),
                ])
            );
            assert_eq!(
                summary.get(&b_handle),
                Some(&vec![info("scroll", false, true, false)])
            );
            // c's only listener was removed, so c is absent from the table entirely.
            assert_eq!(summary.get(&c_handle), None);
            // Exactly the two nodes with live listeners are present.
            assert_eq!(summary.len(), 2);

            // The per-handle reader agrees with the grouped table.
            assert_eq!(host::listeners_for(a_handle), summary[&a_handle]);
        },
    );
}

/// `el.onclick = fn` (no content attribute) is reported as exactly ONE entry sourced
/// `Property` — not a second `AddEventListener` duplicate for the same wrapper.
#[test]
fn property_handler_reports_single_property_entry() {
    with_page("<!doctype html><button id=b></button>", |scope| {
        let button = object(scope, "globalThis.b = document.getElementById('b')");
        eval(scope, "b.onclick = () => {};");
        let handle = host::handle_of(scope, button).unwrap();
        assert_eq!(
            host::listeners_for(handle),
            vec![prop("click")],
            "a property-assigned on* handler is one Property entry, no addEventListener double"
        );
    });
}

/// `addEventListener` keeps its `AddEventListener` source even next to a property handler
/// (regression on the unchanged path), and the two coexist as two distinct entries on the
/// same node and type.
#[test]
fn property_and_add_event_listener_coexist() {
    with_page("<!doctype html><button id=b></button>", |scope| {
        let button = object(scope, "globalThis.b = document.getElementById('b')");
        eval(
            scope,
            "b.onclick = () => {};\
             b.addEventListener('click', () => {});",
        );
        let handle = host::handle_of(scope, button).unwrap();
        assert_eq!(
            host::listeners_for(handle),
            vec![prop("click"), info("click", false, false, false)],
            "one Property (the on* handler) and one AddEventListener (the explicit add)"
        );
    });
}

/// Clearing a property handler (`el.onclick = null`) removes its wrapper listener, so no
/// `Property` entry remains.
#[test]
fn property_handler_cleared_by_null() {
    with_page("<!doctype html><button id=b></button>", |scope| {
        let button = object(scope, "globalThis.b = document.getElementById('b')");
        eval(scope, "b.onclick = () => {};");
        let handle = host::handle_of(scope, button).unwrap();
        assert_eq!(host::listeners_for(handle), vec![prop("click")]);
        eval(scope, "b.onclick = null;");
        assert!(
            host::listeners_for(handle).is_empty(),
            "assigning null removes the property handler's wrapper listener"
        );
    });
}

/// A content-attribute `onclick="…"` handler, once its wrapper is installed (lazy compile on
/// first handler read), is NOT reported as `Property` and is NOT double-reported — it is
/// excluded from the accessor entirely, while a genuine addEventListener on the same node is
/// still reported.
#[test]
fn attribute_handler_is_excluded() {
    with_page(
        "<!doctype html><div id=d onclick=\"globalThis.x=1\"></div>",
        |scope| {
            let div = object(scope, "globalThis.d = document.getElementById('d')");
            // Force the lazy compile + wrapper install (as a page read or dispatch would).
            eval(
                scope,
                "void d.onclick; d.addEventListener('keydown', () => {});",
            );
            let handle = host::handle_of(scope, div).unwrap();
            assert_eq!(
                host::listeners_for(handle),
                vec![info("keydown", false, false, false)],
                "the attribute-derived onclick wrapper is excluded; only the real add shows"
            );
        },
    );
}

/// The grouped summary applies the same sourcing: a node with a property handler reports a
/// `Property` entry, a node with only a content-attribute handler reports nothing from the
/// excluded wrapper, and addEventListener stays `AddEventListener`.
#[test]
fn summary_sources_property_attribute_and_add() {
    with_page(
        "<!doctype html><div id=a></div><div id=b onclick=\"globalThis.y=1\"></div><div id=c></div>",
        |scope| {
            let a = object(scope, "globalThis.a = document.getElementById('a')");
            let b = object(scope, "globalThis.b = document.getElementById('b')");
            let c = object(scope, "globalThis.c = document.getElementById('c')");
            eval(
                scope,
                "a.onclick = () => {};\
                 void b.onclick;\
                 c.addEventListener('scroll', () => {});",
            );
            let a_handle = host::handle_of(scope, a).unwrap();
            let b_handle = host::handle_of(scope, b).unwrap();
            let c_handle = host::handle_of(scope, c).unwrap();

            let summary = host::listeners_summary();
            assert_eq!(summary.get(&a_handle), Some(&vec![prop("click")]));
            // b's only wrapper is attribute-derived, so it is excluded and b is absent.
            assert_eq!(summary.get(&b_handle), None);
            assert_eq!(
                summary.get(&c_handle),
                Some(&vec![info("scroll", false, false, false)])
            );
            assert_eq!(summary.len(), 2);
            assert_eq!(host::listeners_for(a_handle), summary[&a_handle]);
        },
    );
}
