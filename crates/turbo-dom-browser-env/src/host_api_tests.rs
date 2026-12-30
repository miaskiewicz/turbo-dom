//! Embedder entry points of `browser_env` (turbo-surf's native host): nonce hiding, host
//! element creation, the form submission base target, host-delivered event callbacks,
//! interface records and the native document census. Each is asserted through what page
//! script observes afterwards (Chrome's behaviour for the same host step).
use crate::browser_env::*;

/// Install `html` into a fresh context, run `body` with the scope, then reset.
fn with_page(html: &str, body: impl FnOnce(&mut v8::PinScope)) {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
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

fn json(scope: &mut v8::PinScope, source: &str) -> String {
    let value = eval(scope, &format!("JSON.stringify({source})"));
    value.to_rust_string_lossy(scope)
}

fn object<'s>(scope: &mut v8::PinScope<'s, '_>, source: &str) -> v8::Local<'s, v8::Object> {
    v8::Local::<v8::Object>::try_from(eval(scope, source)).unwrap()
}

/// Chrome hides a parsed element's nonce: the content attribute reads "" while the IDL
/// attribute keeps the value; the host updates the internal slot when the attribute changes.
#[test]
fn nonce_hiding_keeps_the_internal_slot() {
    with_page(
        "<!doctype html><script id=s nonce=abc></script><style id=t></style>",
        |scope| {
            let script = object(scope, "globalThis.s = document.getElementById('s')");
            assert_eq!(node_nonce(scope, script).as_deref(), Some("abc"));
            hide_node_nonce(scope, script);
            assert_eq!(
                json(scope, "[s.getAttribute('nonce'), s.nonce, s.outerHTML]"),
                r#"["","abc","<script id=\"s\" nonce=\"\"></script>"]"#
            );
            update_node_nonce(scope, script, "xyz");
            assert_eq!(
                json(scope, "[s.nonce, s.getAttribute('nonce')]"),
                r#"["xyz",""]"#
            );
            assert_eq!(node_nonce(scope, script).as_deref(), Some("xyz"));
            update_node_nonce_units(scope, script, &[0x61, 0xd800, 0x62]);
            assert_eq!(
                json(scope, "[s.nonce.length, s.nonce.charCodeAt(1)]"),
                "[3,55296]"
            );
            // An element whose nonce lives only in its slot keeps no content attribute.
            let style = object(
                scope,
                "globalThis.t = document.getElementById('t'); t.nonce = 'slot'; t",
            );
            hide_node_nonce(scope, style);
            assert_eq!(
                json(scope, "[t.hasAttribute('nonce'), t.nonce]"),
                r#"[false,"slot"]"#
            );
            // Non-elements have no nonce; hiding one is a no-op.
            let text = object(scope, "document.createTextNode('x')");
            assert_eq!(node_nonce(scope, text), None);
            hide_node_nonce(scope, text);
            let plain = v8::Object::new(scope);
            assert_eq!(node_nonce(scope, plain), None);
            hide_node_nonce(scope, plain);
            update_node_nonce(scope, plain, "ignored");
            update_node_nonce_units(scope, plain, &[0x61]);
            assert_eq!(json(scope, "s.nonce"), r#""a\ud800b""#);
        },
    );
}

/// `create_document_element` is `document.createElement` for the host: HTML documents
/// create HTML elements, XML documents create namespace-less elements unless their
/// content type is XHTML; a non-document yields nothing.
#[test]
fn host_element_creation_follows_the_document_kind() {
    with_page("<!doctype html><p id=p></p>", |scope| {
        let document = object(scope, "document");
        let div = create_document_element(scope, document, "DIV").unwrap();
        let global = scope.get_current_context().global(scope);
        let key = v8::String::new(scope, "created").unwrap();
        global.set(scope, key.into(), div.into());
        assert_eq!(
            json(
                scope,
                "[created.localName, created.namespaceURI, created.ownerDocument === document, created.isConnected, created instanceof HTMLDivElement]"
            ),
            r#"["div","http://www.w3.org/1999/xhtml",true,false,true]"#
        );
        let xml = object(
            scope,
            "globalThis.xml = document.implementation.createDocument(null, null)",
        );
        let item = create_document_element(scope, xml, "Item").unwrap();
        let key = v8::String::new(scope, "item").unwrap();
        global.set(scope, key.into(), item.into());
        assert_eq!(
            json(
                scope,
                "[item.localName, item.namespaceURI, item.ownerDocument === xml]"
            ),
            r#"["Item",null,true]"#
        );
        let xhtml = object(
            scope,
            "globalThis.xhtml = document.implementation.createDocument('http://www.w3.org/1999/xhtml', 'html')",
        );
        let body = create_document_element(scope, xhtml, "body").unwrap();
        let key = v8::String::new(scope, "xbody").unwrap();
        global.set(scope, key.into(), body.into());
        assert_eq!(
            json(scope, "[xbody.namespaceURI, xbody.ownerDocument === xhtml]"),
            r#"["http://www.w3.org/1999/xhtml",true]"#
        );
        let p = object(scope, "document.getElementById('p')");
        assert!(create_document_element(scope, p, "div").is_none());
        let plain = v8::Object::new(scope);
        assert!(create_document_element(scope, plain, "div").is_none());
    });
}

/// The form submission target falls back to the first connected `<base target>`.
#[test]
fn base_target_is_the_first_connected_base_with_a_target() {
    with_page(
        "<!doctype html><head><base href=/x></head><form id=f></form>",
        |scope| {
            let form = object(scope, "document.getElementById('f')");
            assert_eq!(form_submission_base_target(scope, form), None);
            eval(scope, "globalThis.loose = document.createElement('base'); loose.setAttribute('target', 'loose')");
            assert_eq!(form_submission_base_target(scope, form), None);
            eval(scope, "document.head.append(loose)");
            assert_eq!(
                form_submission_base_target(scope, form).as_deref(),
                Some("loose")
            );
            eval(scope, "const b = document.createElement('base'); b.setAttribute('target', 'first'); document.head.prepend(b)");
            assert_eq!(
                form_submission_base_target(scope, form).as_deref(),
                Some("first")
            );
        },
    );
}

/// An engine-delivered callback on a non-DOM target (a worker, a media query list) sees the
/// event at its target, trusted, with a one-item path; leaving clears the dispatch state.
#[test]
fn event_callback_state_brackets_a_host_callback() {
    with_page("<!doctype html>", |scope| {
        let event = object(scope, "globalThis.ev = new Event('message'); ev");
        let target = object(scope, "globalThis.tgt = new EventTarget(); tgt");
        event_callback_state(scope, event, target, true);
        assert_eq!(
            json(
                scope,
                "[ev.target === tgt, ev.currentTarget === tgt, ev.eventPhase, ev.isTrusted, ev.composedPath().length, ev.composedPath()[0] === tgt]"
            ),
            "[true,true,2,true,1,true]"
        );
        eval(scope, "ev.stopPropagation(); ev.stopImmediatePropagation()");
        event_callback_state(scope, event, target, false);
        assert_eq!(
            json(
                scope,
                "[ev.target === tgt, ev.currentTarget, ev.eventPhase, ev.isTrusted, ev.composedPath().length]"
            ),
            "[true,null,0,true,0]"
        );
        // The stop flags are cleared, so the event can be delivered again.
        assert_eq!(
            json(
                scope,
                "(() => { let calls = 0; tgt.addEventListener('message', () => calls++); tgt.dispatchEvent(new Event('message')); return calls; })()"
            ),
            "1"
        );
        // A plain object is no event: nothing changes.
        let plain = object(scope, "globalThis.fake = {}; fake");
        event_callback_state(scope, plain, target, true);
        assert_eq!(json(scope, "Object.keys(fake)"), "[]");
    });
}

/// Host interface records are private to the host: page script never sees them.
#[test]
fn interface_records_are_host_private() {
    with_page("<!doctype html>", |scope| {
        let holder = object(scope, "globalThis.holder = {}; holder");
        assert!(get_interface_record(scope, holder).is_none());
        let record = v8::Integer::new(scope, 7);
        assert!(set_interface_record(scope, holder, record.into()));
        let read = get_interface_record(scope, holder).unwrap();
        assert_eq!(read.int32_value(scope), Some(7));
        assert_eq!(
            json(scope, "[Object.getOwnPropertyNames(holder).length, Object.getOwnPropertySymbols(holder).length, Reflect.ownKeys(holder).length]"),
            "[0,0,0]"
        );
    });
}

/// The census counts the current document and every other live native document.
#[test]
fn native_document_census() {
    crate::browser_env::tests::init_v8();
    reset();
    assert_eq!(native_document_count_for_testing(), 0);
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_with_html_checked(scope, "<!doctype html>");
    assert_eq!(native_document_count_for_testing(), 1);
    {
        let child = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, child);
        crate::browser_env::install_independent_html_checked(scope, "<p>child</p>");
    }
    assert_eq!(native_document_count_for_testing(), 2);
    assert_eq!(sweep_collected_documents(), 0);
    reset();
    assert_eq!(native_document_count_for_testing(), 0);
}

/// Retired iframe-like child contexts become collectible once nothing holds them, and the
/// host's sweep then reclaims every stale frame's native-document record (turbo-dom#397).
/// Before 0.8.1 the sweep walked each record but failed to drop its weak Document handle, so
/// the surf test's `cleared` reported 0 instead of the count V8 had actually collected.
#[test]
fn retired_frame_weak_context_handles_are_pruned_after_gc() {
    crate::browser_env::tests::init_v8();
    reset();
    assert_eq!(native_document_count_for_testing(), 0);
    let isolate = &mut crate::browser_env::tests::new_isolate();
    const N: usize = 3;
    // Hold each child document in an isolate-level Global, as a surf page's JS
    // holds every retired iframe's `contentDocument`. Dropping the Global later
    // is the "release" that lets a full GC collect that frame's context.
    let mut held: Vec<v8::Global<v8::Object>> = Vec::new();
    {
        v8::scope!(let scope, isolate);
        let main = v8::Context::new(scope, Default::default());
        let main_scope = &mut v8::ContextScope::new(scope, main);
        crate::browser_env::install_with_html_checked(main_scope, "<!doctype html>");
        for _ in 0..N {
            v8::scope!(let child_scope, main_scope);
            let child = v8::Context::new(child_scope, Default::default());
            let scope = &mut v8::ContextScope::new(child_scope, child);
            crate::browser_env::install_independent_html_checked(scope, "<p>retired</p>");
            let document =
                v8::Script::compile(scope, v8::String::new(scope, "document").unwrap(), None)
                    .unwrap()
                    .run(scope)
                    .unwrap()
                    .to_object(scope)
                    .unwrap();
            held.push(v8::Global::new(scope, document));
        }
        assert_eq!(native_document_count_for_testing(), 1 + N);
        // Nothing is stale yet: every retired frame's document is still held.
        for _ in 0..3 {
            main_scope.low_memory_notification();
        }
        assert_eq!(sweep_collected_documents(), 0);
        // Release the holds on the retired frames' documents.
        held.clear();
        for _ in 0..3 {
            main_scope.low_memory_notification();
        }
        assert_eq!(sweep_collected_documents(), N);
        assert_eq!(native_document_count_for_testing(), 1);
    }
    reset();
}

/// The host's Trusted Types entry points: a sink input converts through the document's
/// policy (a typed value is unwrapped exactly, a string passes only while the policy allows
/// it), and the engine's code-generation check reads only genuine TrustedScript values.
#[test]
fn trusted_types_host_conversion() {
    with_page("<!doctype html><body></body>", |scope| {
        let document = object(scope, "document");
        let typed = eval(
            scope,
            "globalThis.typed = trustedTypes.createPolicy('host', { createScript: s => s + ';' }).createScript('a + 1'); typed",
        );
        let text = v8::String::new(scope, "b + 2").unwrap().into();
        let source = trusted_script_source(scope, typed).unwrap();
        assert_eq!(source.to_rust_string_lossy(scope), "a + 1;");
        assert!(trusted_script_source(scope, text).is_none());
        let html = eval(scope, "trustedTypes.emptyHTML");
        assert!(trusted_script_source(scope, html).is_none());
        let converted =
            trusted_type_string(scope, document, typed, "TrustedScript", "eval", "").unwrap();
        assert_eq!(converted.to_rust_string_lossy(scope), "a + 1;");
        let converted =
            trusted_type_string(scope, document, text, "TrustedScript", "eval", "").unwrap();
        assert_eq!(converted.to_rust_string_lossy(scope), "b + 2");
        // A policy that refuses string sinks: the string is rejected (with a TypeError), the
        // typed value still converts.
        let deny =
            v8::Local::<v8::Function>::try_from(eval(scope, "(action => action !== 'sink')"))
                .unwrap();
        assert!(install_trusted_types_policy(scope, deny));
        {
            v8::tc_scope!(let scope, scope);
            assert!(
                trusted_type_string(scope, document, text, "TrustedScript", "eval", "").is_none()
            );
            let error = scope
                .exception()
                .map(|error| error.to_rust_string_lossy(scope));
            assert!(
                error
                    .as_deref()
                    .is_some_and(|error| error.starts_with("TypeError")),
                "{error:?}"
            );
        }
        let converted =
            trusted_type_string(scope, document, typed, "TrustedScript", "eval", "").unwrap();
        assert_eq!(converted.to_rust_string_lossy(scope), "a + 1;");
    });
}

/// The census counts listeners subscribed to an AbortSignal: adding one with a signal adds
/// a subscription (a plain listener does not), aborting the signal removes it.
#[test]
fn native_listener_census() {
    with_page("<!doctype html><p id=p></p>", |scope| {
        let before = native_listener_subscription_count_for_testing();
        eval(
            scope,
            "globalThis.p = document.getElementById('p'); p.addEventListener('click', () => {})",
        );
        assert_eq!(native_listener_subscription_count_for_testing(), before);
        eval(scope, "globalThis.controller = new AbortController(); p.addEventListener('click', () => {}, { signal: controller.signal })");
        assert_eq!(native_listener_subscription_count_for_testing(), before + 1);
        eval(scope, "controller.abort()");
        assert_eq!(native_listener_subscription_count_for_testing(), before);
    });
}

/// V8's interceptor inline-cache hazard: a load site that read an absent property through
/// the missing-member interceptor still sees the property once it becomes a real own one.
#[test]
fn absent_member_reads_see_later_own_properties() {
    with_page("<!doctype html><p id=p></p>", |scope| {
        assert_eq!(
            json(
                scope,
                "(() => { const p = document.getElementById('p'); const read = n => n.__reactProps$x; const before = []; for (let i = 0; i < 2000; i++) before.push(read(p)); p.__reactProps$x = 7; return [before.every(v => v === undefined), read(p), '__reactProps$x' in document.body]; })()"
            ),
            "[true,7,false]"
        );
    });
}

#[test]
fn ordinary_element_properties_and_missing_member_logging() {
    with_page("<!doctype html><p id=p></p>", |scope| {
        MISSING.with(|missing| missing.borrow_mut().clear());
        assert_eq!(
            json(
                scope,
                r#"(() => {
                const p = document.getElementById('p');
                const absent = p.__nativeMissingProbe === undefined;
                const present = '__nativeMissingProbe' in p;
                p.__nativeMissingProbe = 7;
                const own = p.__nativeMissingProbe;
                const symbol = Symbol('native-property');
                p[symbol] = 9;
                const proto = Object.getPrototypeOf(p);
                Object.defineProperty(proto, '__nativeInheritedProbe', {
                    configurable: true, get() { return 13; }
                });
                const inherited = p.__nativeInheritedProbe;
                delete proto.__nativeInheritedProbe;
                delete p.__nativeMissingProbe;
                return [absent, present, own, p[symbol], inherited,
                    p.__nativeMissingProbe === undefined,
                    '__nativeMissingProbe' in p];
            })()"#
            ),
            "[true,false,7,9,13,true,false]"
        );
        let recorded = MISSING.with(|missing| {
            missing
                .borrow()
                .get("__nativeMissingProbe")
                .copied()
                .unwrap_or(0)
        });
        assert_eq!(recorded > 0, log_enabled());
        MISSING.with(|missing| missing.borrow_mut().clear());
    });
}

/// The host's form entry-list transaction: entries read the form's controls; while a
/// FormData-constructor transaction holds the form, no further entry list is built (the
/// constructing-entry-list flag) until the host finishes it. Finishing anything but a form
/// changes nothing. Without a host FormData runtime there is no formdata dispatcher.
#[test]
fn form_entry_list_transactions_and_formdata_dispatch() {
    with_page(
        "<!doctype html><form id=f><input name=a value=1><button name=b value=2>s</button></form><div id=d></div>",
        |scope| {
            let form = object(scope, "globalThis.f = document.getElementById('f')");
            let none: v8::Local<v8::Value> = v8::undefined(scope).into();
            let rows = |scope: &mut v8::PinScope, value: Option<v8::Local<v8::Array>>| {
                value.map(|array| {
                    let global = scope.get_current_context().global(scope);
                    let key = v8::String::new(scope, "rows").unwrap();
                    global.set(scope, key.into(), array.into());
                    json(scope, "rows")
                })
            };
            let entries = r#"[["a","1"]]"#.to_string();
            let read = form_submission_entries(scope, form, none);
            assert_eq!(rows(scope, read), Some(entries.clone()));
            let submitter = eval(scope, "f.querySelector('button')");
            let read = form_submission_entries(scope, form, submitter);
            assert_eq!(rows(scope, read), Some(r#"[["a","1"],["b","2"]]"#.to_string()));
            let held = begin_form_data_constructor_entries(scope, form.into(), none);
            assert_eq!(rows(scope, held), Some(entries.clone()));
            assert!(begin_form_data_constructor_entries(scope, form.into(), none).is_none());
            assert!(form_submission_entries(scope, form, none).is_none());
            // Finishing a non-form, a non-node or a non-object leaves the transaction held.
            let div = eval(scope, "document.getElementById('d')");
            finish_form_data_constructor(scope, div);
            let plain = eval(scope, "({})");
            finish_form_data_constructor(scope, plain);
            let five = v8::Integer::new(scope, 5).into();
            finish_form_data_constructor(scope, five);
            assert!(form_submission_entries(scope, form, none).is_none());
            finish_form_data_constructor(scope, form.into());
            let read = begin_form_data_constructor_entries(scope, form.into(), none);
            assert_eq!(rows(scope, read), Some(entries));
            finish_form_data_constructor(scope, form.into());
            eval(scope, "globalThis.seen = []; f.addEventListener('formdata', () => seen.push(1))");
            let data = eval(scope, "({})");
            assert!(!dispatch_formdata_event(scope, form, data));
            assert_eq!(json(scope, "seen"), "[]");
        },
    );
}

/// Both host form callbacks need a native document: without one they do not register.
#[test]
fn form_host_callbacks_without_a_document() {
    crate::browser_env::tests::init_v8();
    reset();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    let code = v8::String::new(scope, "(() => true)").unwrap();
    let value = v8::Script::compile(scope, code, None)
        .unwrap()
        .run(scope)
        .unwrap();
    let callback = v8::Local::<v8::Function>::try_from(value).unwrap();
    assert!(!install_form_submission_handler(scope, callback));
    assert!(!install_form_value_reader(scope, callback));
    crate::browser_env::install_with_html_checked(scope, "<!doctype html><form></form>");
    assert!(install_form_submission_handler(scope, callback));
    assert!(install_form_value_reader(scope, callback));
    reset();
}

/// Light-document membership and composed containment answer only for nodes: shadow-tree
/// nodes are composed descendants of their host but not light document nodes, detached
/// nodes are neither, and nodes of different realms never contain each other.
#[test]
fn light_membership_and_composed_containment() {
    with_page("<!doctype html><div id=host></div>", |scope| {
        let host = object(scope, "globalThis.host = document.getElementById('host')");
        let inner = object(
            scope,
            "const root = host.attachShadow({ mode: 'open' }); root.innerHTML = '<b>i</b>'; root.firstChild",
        );
        let detached = object(scope, "document.createElement('i')");
        let body = object(scope, "document.body");
        let plain = object(scope, "({})");
        assert!(is_light_document_node(scope, host));
        assert!(!is_light_document_node(scope, inner));
        assert!(!is_light_document_node(scope, detached));
        assert!(!is_light_document_node(scope, plain));
        assert!(composed_contains_node(scope, body, inner));
        assert!(composed_contains_node(scope, host, host));
        assert!(!composed_contains_node(scope, inner, host));
        assert!(!composed_contains_node(scope, body, detached));
        assert!(!composed_contains_node(scope, plain, host));
        assert!(!composed_contains_node(scope, body, plain));
        let child = v8::Context::new(scope, Default::default());
        let foreign = {
            let scope = &mut v8::ContextScope::new(scope, child);
            crate::browser_env::install_independent_html_checked(scope, "<p>child</p>");
            let code = v8::String::new(scope, "document.body").unwrap();
            let value = v8::Script::compile(scope, code, None)
                .unwrap()
                .run(scope)
                .unwrap();
            v8::Global::new(scope, v8::Local::<v8::Object>::try_from(value).unwrap())
        };
        let foreign = v8::Local::new(scope, &foreign);
        assert!(!composed_contains_node(scope, body, foreign));
        assert!(!composed_contains_node(scope, foreign, body));
    });
}

/// A host submission handler that throws while a click submits a form: the error is
/// reported to the window (as an uncaught exception would be) and the click completes.
#[test]
fn throwing_submission_handler_is_reported() {
    with_page(
        "<!doctype html><form id=f action=/go><button id=b>go</button></form>",
        |scope| {
            let handler = v8::Local::<v8::Function>::try_from(eval(
                scope,
                "(operation => { if (operation === 'submit') throw new RangeError('host handler'); return true; })",
            ))
            .unwrap();
            assert!(install_form_submission_handler(scope, handler));
            assert_eq!(
                json(
                    scope,
                    "(() => { const seen = []; window.onerror = (message, source, line, column, error) => { seen.push(error && error.message); return true; }; document.getElementById('f').addEventListener('submit', () => seen.push('submit')); document.getElementById('b').click(); window.onerror = null; return seen; })()"
                ),
                r#"["submit","host handler"]"#
            );
        },
    );
}

#[test]
fn canvas_host_uses_private_records_without_guest_aliases_or_hooks() {
    with_page("<!doctype html><body></body>", |scope| {
        assert_eq!(json(scope,"[document.canvasHost,globalThis.__canvasResetNative,globalThis.__canvasProxyNative]"),"[null,null,null]");
        let document = object(scope, "document");
        let record = get_interface_record(scope, document)
            .unwrap()
            .to_object(scope)
            .unwrap();
        let name = v8::String::new(scope, "canvasHost").unwrap();
        let host = record.get(scope, name.into()).unwrap();
        assert!(
            host.is_object(),
            "host-only canonical canvas seam is missing"
        );
        let global = scope.get_current_context().global(scope);
        let key = v8::String::new(scope, "__canvasTestHost").unwrap();
        global.set(scope, key.into(), host);
        let actual = json(
            scope,
            r#"(() => {
          const host=__canvasTestHost,cv=document.createElement('canvas');cv.width=2;cv.height=1;
          const ctx=cv.getContext('2d');ctx.putImageData(new ImageData(new Uint8ClampedArray([12,34,56,255]),1),0,0);
          let calls=0;const fail=()=>{calls++;throw Error('guest hook')};
          for(const [target,name] of [[cv,'__ctx2d'],[cv,'width'],[cv,'height'],[ctx,'_ops'],[ctx,'canvas']])Object.defineProperty(target,name,{get:fail,configurable:true});
          Object.defineProperty(Array.prototype,'toJSON',{get:fail,configurable:true});Object.defineProperty(Object.prototype,'toJSON',{get:fail,configurable:true});
          let answer;try{
            const ops=JSON.parse(host.snapshotJSON(ctx));
            answer=[host.readContext(cv)===ctx,host.readCanvas(ctx)===cv,host.size(cv),ops[0][0],ops[0][1][0].data[0],cv.getContext('2d')===ctx,calls];
          }finally{delete Array.prototype.toJSON;delete Object.prototype.toJSON}
          const fresh=document.createElement('canvas'),other=document.implementation.createHTMLDocument('').createElement('canvas');other.getContext('2d');
          answer.push(host.readContext(fresh),host.size(fresh),host.readContext(other),host.size(other),host.readContext({}),host.readCanvas({}),host.snapshotJSON({}),host.size({}));
          return answer;
        })()"#,
        );
        assert_eq!(
            actual,
            r#"[true,true,[2,1],"putImageData",12,true,0,null,[300,150],null,null,null,null,null,null]"#
        );
    });
}

#[path = "canvas_guard_tests.rs"]
mod canvas_guard_tests;

fn canvas_host_probe(code: &str) -> String {
    canvas_mode_probe(code, DomConformance::default())
}
fn canvas_mode_probe(code: &str, mode: DomConformance) -> String {
    let mut answer = String::new();
    with_page("<!doctype html><body></body>", |scope| {
        set_dom_conformance(scope, mode);
        let document = object(scope, "document");
        let record = get_interface_record(scope, document)
            .unwrap()
            .to_object(scope)
            .unwrap();
        let key = v8::String::new(scope, "canvasHost").unwrap();
        let host = record.get(scope, key.into()).unwrap();
        let global = scope.get_current_context().global(scope);
        let key = v8::String::new(scope, "__canvasRestoreHost").unwrap();
        global.set(scope, key.into(), host);
        let key = v8::String::new(scope, "imageHost").unwrap();
        let image = record.get(scope, key.into()).unwrap();
        let key = v8::String::new(scope, "__canvasImageHost").unwrap();
        global.set(scope, key.into(), image);
        answer = json(scope, code);
        branch_coverage::save(scope);
    });
    answer
}

/// Path copying uses the genuine private brand, even across iframe realms or
/// after prototype changes. String conversion keeps Web IDL semantics.
#[test]
fn path2d_copy_and_conversion_use_genuine_brand() {
    let answer = canvas_host_probe(
        r#"(() => {
      const host=__canvasRestoreHost, canvas=document.createElement('canvas'), ctx=canvas.getContext('2d');
      const frame=document.createElement('iframe');document.body.append(frame);
      const foreign=new frame.contentWindow.Path2D();foreign.rect(1,2,3,4);
      Object.setPrototypeOf(foreign, null);foreign.toString=()=>{throw Error('wrong coercion')};
      const copy=new Path2D(foreign);ctx.fill(copy);
      frame.contentWindow.Path2D.prototype.rect.call(foreign,30,31,32,33);
      const spoof=Object.create(Path2D.prototype);let calls=0;
      spoof.toString=()=>{calls++;return 'M5 6L7 8'};
      ctx.fill(new Path2D(spoof));
      const real=new Path2D();real.rect(9,10,11,12);Object.setPrototypeOf(real,null);
      ctx.fill(new Path2D(real));
      class Sub extends Path2D {} const sub=new Sub();sub.rect(13,14,15,16);ctx.fill(new Path2D(sub));
      let symbol=false;try{new Path2D(Symbol())}catch(e){symbol=e instanceof TypeError}
      let symbolObject=false;try{new Path2D({[Symbol.toPrimitive](){return Symbol()}})}catch(e){symbolObject=e instanceof TypeError}
      const old=globalThis.String;globalThis.String=()=>{throw Error('patched String')};
      try{ctx.fill(new Path2D('M17 18L19 20'))}finally{globalThis.String=old}
      let reentry=0;ctx.fill(new Path2D({toString(){reentry++;new Path2D();return 'M21 22'}}));
      let spoofAdd=false;try{new Path2D().addPath(spoof)}catch(e){spoofAdd=e instanceof TypeError}
      const combined=new Path2D();combined.addPath(foreign);ctx.fill(combined);
      const ops=JSON.parse(host.snapshotJSON(ctx));
      return [calls,symbol,symbolObject,reentry,spoofAdd,!('__nativePathRecord' in globalThis),ops.filter(o=>['rect','moveTo','lineTo'].includes(o[0]))];
    })()"#,
    );
    assert_eq!(
        answer,
        r#"[1,true,true,1,true,true,[["rect",[1,2,3,4]],["moveTo",[5,6]],["lineTo",[7,8]],["rect",[9,10,11,12]],["rect",[13,14,15,16]],["moveTo",[17,18]],["lineTo",[19,20]],["moveTo",[21,22]],["rect",[1,2,3,4]],["rect",[30,31,32,33]]]]"#
    );
}

/// A Path2D roundRect radius is an unrestricted double: an explicit NaN (a scalar or a
/// DOMPointInit member) is recorded as-is (JSON-serialized to `null`), while a missing DOMPointInit
/// member defaults to 0 — the old `+r.x || 0` coercion wrongly turned an explicit NaN member into
/// 0. Read the recorded radii back through the canvas host op-log snapshot (F8).
#[test]
fn path2d_round_rect_radius_keeps_nan_and_defaults_missing_member() {
    let answer = canvas_host_probe(
        r#"(() => {
      const host=__canvasRestoreHost,cv=document.createElement('canvas');cv.width=20;cv.height=20;
      const ctx=cv.getContext('2d');
      const a=new Path2D();a.roundRect(0,0,10,10,{x:NaN,y:2});
      const b=new Path2D();b.roundRect(0,0,10,10,NaN);
      const c=new Path2D();c.roundRect(0,0,10,10,{x:5});
      ctx.fill(a);ctx.fill(b);ctx.fill(c);
      const ops=JSON.parse(host.snapshotJSON(ctx));
      return ops.filter(op=>op[0]==='roundRect').map(op=>op[1][4]);
    })()"#,
    );
    // NaN serializes to JSON null; the missing DOMPointInit `y` defaults to 0, not NaN.
    assert_eq!(answer, "[[[null,2]],[null],[[5,0]]]");
}

#[test]
fn canvas_host_restores_full_pixels_with_fresh_state_and_partial_updates() {
    let answer = canvas_host_probe(
        r#"(() => {
      const host=__canvasRestoreHost,cv=document.createElement('canvas');cv.width=2;cv.height=1;
      const seed=JSON.stringify([['putImageData',[{width:2,height:1,data:[201,77,13,77,64,128,192,255],colorSpace:'srgb',pixelFormat:'rgba-unorm8'},0,0,0,0,2,1]]]);
      if(typeof host.restoreJSON!=='function')throw Error('missing private restoreJSON');
      const ctx=host.restoreJSON(cv,seed),image=ctx.getImageData(0,0,2,1);
      ctx.putImageData(new ImageData(new Uint8ClampedArray([12,34,56,255]),1),1,0);
      const partial=Array.from(ctx.getImageData(0,0,2,1).data);
      ctx.fillStyle='red';ctx.globalAlpha=0.25;ctx.translate(5,0);ctx.save();ctx.setLineDash([1,2]);
      const same=host.restoreJSON(cv,seed)===ctx;
      const state=[ctx.fillStyle,ctx.globalAlpha,ctx.getLineDash(),JSON.parse(host.snapshotJSON(ctx)).map(op=>op[0])];
      ctx.restore();ctx.fillRect(0,0,1,1);
      const commands=JSON.parse(host.snapshotJSON(ctx));
      cv.width=3;
      return [image instanceof ImageData,image.data instanceof Uint8ClampedArray,Array.from(image.data),partial,same,state,commands.map(op=>op[0]),commands[2][2],Array.from(ctx.getImageData(0,0,1,1).data)];
    })()"#,
    );
    assert_eq!(
        answer,
        r##"[true,true,[202,76,13,77,64,128,192,255],[202,76,13,77,12,34,56,255],true,["#000000",1,[],["putImageData"]],["putImageData","restore","fillRect"],"#000000",[0,0,0,0]]"##
    );
}

#[test]
fn canvas_host_rejects_invalid_restore_atomically() {
    let answer = canvas_host_probe(
        r#"(() => {
      const host=__canvasRestoreHost,cv=document.createElement('canvas');cv.width=2;cv.height=1;
      const ctx=cv.getContext('2d');ctx.fillStyle='red';ctx.putImageData(new ImageData(new Uint8ClampedArray([12,34,56,255]),1),0,0);
      const before=host.snapshotJSON(ctx),make=()=>[['putImageData',[{width:2,height:1,data:[1,2,3,255,4,5,6,255],colorSpace:'srgb',pixelFormat:'rgba-unorm8'},0,0,0,0,2,1]]];
      const bad=['{','[]','[[[[[[[[0]]]]]]]]'];
      for(const mutate of [s=>s.push(s[0]),s=>s[0][0]='fillRect',s=>s[0][1][1]=1,s=>s[0][1][5]=1,s=>s[0][1][0].width=3,s=>s[0][1][0].data.pop(),s=>s[0][1][0].data[0]=-1,s=>s[0][1][0].data[0]=256,s=>s[0][1][0].data[0]=1.5,s=>s[0][1][0].data[0]=[[1]],s=>s[0][1][0].data[0]='1',s=>s[0][1][0].pixelFormat='rgba-float16',s=>s[0][1][0].colorSpace='display-p3',s=>s[0][1][0].extra=1]){const s=make();mutate(s);bad.push(JSON.stringify(s))}
      let rejected=0,unchanged=true;
      for(const text of bad){try{host.restoreJSON(cv,text)}catch(e){rejected++}unchanged=unchanged&&host.snapshotJSON(ctx)===before&&ctx.fillStyle==='#ff0000'&&ctx.getImageData(0,0,1,1).data[0]===12}
      const fresh=document.createElement('canvas');fresh.width=2;fresh.height=1;try{host.restoreJSON(fresh,'[]')}catch(e){}
      const foreign=document.implementation.createHTMLDocument('').createElement('canvas');
      const huge=document.createElement('canvas');huge.width=2147483647;huge.height=2147483647;const big=make();big[0][1][0].width=huge.width;big[0][1][0].height=huge.height;big[0][1][5]=huge.width;big[0][1][6]=huge.height;
      let budget='none';try{host.restoreJSON(huge,JSON.stringify(big))}catch(e){budget=e.name}
      return [rejected===bad.length,unchanged,host.readContext(fresh),host.restoreJSON(foreign,JSON.stringify(make())),host.restoreJSON({},'bad'),budget,host.readContext(huge)];
    })()"#,
    );
    assert_eq!(answer, "[true,true,null,null,null,\"RangeError\",null]");
}

#[test]
fn canvas_host_restore_uses_captured_intrinsics_and_private_methods() {
    let answer = canvas_host_probe(
        r#"(() => {
      const host=__canvasRestoreHost,cv=document.createElement('canvas');cv.width=2;cv.height=1;
      const seed=JSON.stringify([['putImageData',[{width:2,height:1,data:[12,34,56,255,0,0,0,0],colorSpace:'srgb',pixelFormat:'rgba-unorm8'},0,0,0,0,2,1]]]);
      const original={define:Object.defineProperty,keys:Object.keys,descriptor:Object.getOwnPropertyDescriptor,parse:JSON.parse,each:Array.prototype.forEach,ImageData,Uint8ClampedArray};
      let calls=0;const fail=()=>{calls++;throw Error('guest hook')};
      for(const name of ['getContext','__ctx2d','width','height'])original.define(cv,name,{__proto__:null,get:fail,configurable:false});
      original.define(Array.prototype,'toJSON',{__proto__:null,get:fail,configurable:true});original.define(Object.prototype,'toJSON',{__proto__:null,get:fail,configurable:true});
      original.define(Object.prototype,'value',{__proto__:null,get:fail,configurable:true});original.define(Object.prototype,'get',{__proto__:null,get:fail,configurable:true});original.define(Object.prototype,'letterSpacing',{__proto__:null,get:fail,configurable:true});
      Object.keys=fail;Object.defineProperty=fail;Object.getOwnPropertyDescriptor=fail;JSON.parse=fail;Array.prototype.forEach=fail;globalThis.ImageData=fail;globalThis.Uint8ClampedArray=fail;
      let ctx,snapshot;
      try{ctx=host.restoreJSON(cv,seed);snapshot=host.snapshotJSON(ctx)}finally{
        delete Object.prototype.value;delete Object.prototype.get;delete Object.prototype.letterSpacing;delete Object.prototype.toJSON;delete Array.prototype.toJSON;
        Object.keys=original.keys;Object.defineProperty=original.define;Object.getOwnPropertyDescriptor=original.descriptor;JSON.parse=original.parse;Array.prototype.forEach=original.each;globalThis.ImageData=original.ImageData;globalThis.Uint8ClampedArray=original.Uint8ClampedArray;
      }
      const first=Array.from(ctx.getImageData(0,0,2,1).data),same=host.readContext(cv)===ctx;
      const put=ctx.putImageData;original.define(ctx,'putImageData',{get:fail,configurable:false});original.define(ctx,'_ops',{get:fail,configurable:false});
      host.restoreJSON(cv,seed);put.call(ctx,new ImageData(new Uint8ClampedArray([64,128,192,255]),1),1,0);
      return [calls,same,first,JSON.parse(snapshot)[0][0],Array.from(ctx.getImageData(1,0,1,1).data),host.size(cv)];
    })()"#,
    );
    assert_eq!(
        answer,
        r#"[0,true,[12,34,56,255,0,0,0,0],"putImageData",[64,128,192,255],[2,1]]"#
    );
}

#[test]
fn canvas_host_restore_rejects_locked_logs_without_changing_prior_state() {
    let answer = canvas_host_probe(
        r#"(() => {
      const host=__canvasRestoreHost,checks=[];
      for(const lock of [Object.freeze,Object.preventExtensions,log=>Object.defineProperty(log,'0',{configurable:false})]){
        const cv=document.createElement('canvas');cv.width=1;cv.height=1;const ctx=cv.getContext('2d');
        ctx.fillStyle='red';ctx.putImageData(new ImageData(new Uint8ClampedArray([12,34,56,255]),1),0,0);
        const before=host.snapshotJSON(ctx),seed=before;lock(ctx._ops);
        let name='none';try{host.restoreJSON(cv,seed)}catch(e){name=e.name}
        checks.push([name,host.snapshotJSON(ctx)===before,ctx.fillStyle,Array.from(ctx.getImageData(0,0,1,1).data)]);
      }
      return checks;
    })()"#,
    );
    assert_eq!(
        answer,
        r##"[["TypeError",true,"#ff0000",[12,34,56,255]],["TypeError",true,"#ff0000",[12,34,56,255]],["TypeError",true,"#ff0000",[12,34,56,255]]]"##
    );
}

#[cfg(feature = "host-internals")]
#[test]
fn cached_own_box_requires_a_warmed_stable_own_none_snapshot() {
    use crate::host_internals::{cached_own_box, CachedOwnBox};
    with_page("<!doctype html><style id=s>/* payload */</style><script id=script type=application/json>payload</script><div id=hidden hidden></div><div id=contents style='display:contents'><span>shown</span></div><div style='display:none'><div id=child>hidden by ancestor</div></div>", |scope| {
        scope.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
        for id in ["s","script","hidden"] {
            let element=object(scope,&format!("document.getElementById('{id}')"));
            assert_eq!(cached_own_box(scope,element),CachedOwnBox::Unknown);
            eval(scope,&format!("getComputedStyle(document.getElementById('{id}')).position"));
            assert_eq!(cached_own_box(scope,element),CachedOwnBox::DisplayNone,"{id}");
        }
        for id in ["contents","child"] {
            let element=object(scope,&format!("document.getElementById('{id}')"));
            eval(scope,&format!("getComputedStyle(document.getElementById('{id}')).position"));
            assert_eq!(cached_own_box(scope,element),CachedOwnBox::Unknown,"{id}");
        }
    });
}

#[cfg(feature = "host-internals")]
mod cached_box_contracts {
    use super::{eval, json, object, with_page};
    use crate::browser_env::{bind_method, crate_surface::engine_namespace};
    use crate::host_internals::{cached_own_box, CachedOwnBox};
    use std::cell::Cell;

    thread_local! { static PROVIDER_CALLS: Cell<usize> = const { Cell::new(0) }; }
    fn provider(
        scope: &mut v8::PinScope,
        _args: v8::FunctionCallbackArguments,
        _rv: v8::ReturnValue,
    ) {
        PROVIDER_CALLS.with(|count| count.set(count.get() + 1));
        let message = v8::String::new(scope, "geometry/media provider called").unwrap();
        let error = v8::Exception::error(scope, message);
        scope.throw_exception(error);
    }
    fn trap_providers(scope: &mut v8::PinScope) {
        let namespace = engine_namespace(scope).unwrap();
        for name in ["layoutUsedSize", "resolveTransform", "mediaTextMatches"] {
            bind_method(scope, namespace, name, provider);
        }
        PROVIDER_CALLS.with(|count| count.set(0));
    }
    fn calls() -> usize {
        PROVIDER_CALLS.with(Cell::get)
    }
    fn warm<'s>(scope: &mut v8::PinScope<'s, '_>, id: &str) -> v8::Local<'s, v8::Object> {
        eval(
            scope,
            &format!("getComputedStyle(document.getElementById('{id}')).position"),
        );
        object(scope, &format!("document.getElementById('{id}')"))
    }

    #[test]
    fn cached_own_box_never_calls_style_layout_media_or_guest_getters() {
        with_page("<!doctype html><style>@media(min-width:1px){.other{display:block}}</style><style id=s>/* module */</style><style id=cold>/* cold */</style>", |scope| {
            scope.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
            let element=warm(scope,"s");
            trap_providers(scope);
            eval(scope,r#"globalThis.guestReads=0;const poison=()=>{guestReads++;throw new Error('guest getter')};Object.defineProperty(globalThis,'innerWidth',{get:poison,configurable:true});globalThis.getComputedStyle=poison;Object.defineProperty(CSSStyleDeclaration.prototype,'display',{get:poison,configurable:true});Object.defineProperty(Node.prototype,'parentNode',{get:poison,configurable:true});"#);
            for _ in 0..20 { assert_eq!(cached_own_box(scope,element),CachedOwnBox::DisplayNone); }
            let cold=object(scope,"document.getElementById('cold')");
            assert_eq!(cached_own_box(scope,cold),CachedOwnBox::Unknown);
            eval(scope,"document.getElementById('s').setAttribute('style','display:block')");
            assert_eq!(cached_own_box(scope,element),CachedOwnBox::Unknown);
            assert_eq!(calls(),0);
            assert_eq!(json(scope,"guestReads"),"0");
            let namespace=engine_namespace(scope).unwrap();
            let name=v8::String::new(scope,"layoutUsedSize").unwrap();
            let function=namespace.get(scope,name.into()).unwrap();
            let function=v8::Local::<v8::Function>::try_from(function).unwrap();
            v8::tc_scope!(let caught, scope);
            assert!(function.call(caught,namespace.into(),&[element.into()]).is_none());
            assert_eq!(calls(),1,"provider control must really throw");
        });
    }

    #[test]
    fn cached_own_box_refuses_potential_display_effect_and_unsupported_branches() {
        let rules = [
            "style{display:block}",
            "style{display:contents}",
            "style{display:inherit}",
            "style{display:none!important}style{display:block}",
            "@media(max-width:0px){style{display:block}}",
            "@supports(not-a-property:invalid){style{display:block}}",
            "@container(min-width:1px){style{display:block}}",
            "@starting-style{style{display:block}}",
            "style:hover{display:block}",
            "style{all:initial}",
            "style{animation:missing 1s}",
            "style{transition:display 1s}",
            "style{--box:none;display:var(--box)}",
        ];
        for rule in rules {
            with_page(&format!("<!doctype html><style>{rule}</style><div style='container-type:inline-size;width:100px'><style id=s>/* module */</style></div>"),|scope|{
                scope.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
                let element=warm(scope,"s");
                assert_eq!(cached_own_box(scope,element),CachedOwnBox::Unknown,"{rule}");
            });
        }
    }

    #[test]
    fn cached_own_box_refreshes_after_mutation_and_base_or_sibling_reuse() {
        with_page("<!doctype html><style id=rules>.visible{display:block}</style><style id=a>/* a */</style><style id=b>/* b */</style>",|scope|{
            scope.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
            let a=warm(scope,"a");let b=warm(scope,"b");
            assert_eq!(cached_own_box(scope,a),CachedOwnBox::DisplayNone);
            assert_eq!(cached_own_box(scope,b),CachedOwnBox::DisplayNone);
            eval(scope,"document.getElementById('a').className='visible'");
            assert_eq!(cached_own_box(scope,a),CachedOwnBox::Unknown);
            warm(scope,"a");assert_eq!(cached_own_box(scope,a),CachedOwnBox::Unknown);
            warm(scope,"b");assert_eq!(cached_own_box(scope,b),CachedOwnBox::DisplayNone);
            eval(scope,"document.getElementById('a').className='';document.getElementById('b').style.display='block'");
            warm(scope,"a");assert_eq!(cached_own_box(scope,a),CachedOwnBox::DisplayNone);
            warm(scope,"b");assert_eq!(cached_own_box(scope,b),CachedOwnBox::Unknown);
            eval(scope,"document.getElementById('rules').sheet.insertRule('style{display:block!important}',0)");
            assert_eq!(cached_own_box(scope,a),CachedOwnBox::Unknown);
            warm(scope,"a");assert_eq!(cached_own_box(scope,a),CachedOwnBox::Unknown);
            eval(scope,"document.getElementById('rules').sheet.deleteRule(0)");
            warm(scope,"a");assert_eq!(cached_own_box(scope,a),CachedOwnBox::DisplayNone);
        });
    }

    #[test]
    fn cached_own_box_does_not_promote_a_swallowed_provider_failure() {
        with_page("<!doctype html><style id=s>/* module */</style>", |scope| {
            scope.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
            trap_providers(scope);
            let element = warm(scope, "s");
            assert!(
                calls() > 0,
                "ordinary computation reaches the throwing hook"
            );
            let before = calls();
            assert_eq!(cached_own_box(scope, element), CachedOwnBox::Unknown);
            assert_eq!(calls(), before);
        });
    }
}

#[cfg(feature = "host-internals")]
#[test]
fn cached_own_box_validates_brands_owner_activity_and_explicit_checkpoints() {
    use crate::host_internals::{cached_own_box, CachedOwnBox};
    with_page(
        "<!doctype html><style id=s>/* module */</style><div id=host></div><svg id=svg></svg>",
        |scope| {
            let element = object(scope, "document.getElementById('s')");
            eval(
                scope,
                "getComputedStyle(document.getElementById('s')).position",
            );
            assert_eq!(cached_own_box(scope, element), CachedOwnBox::Unknown);
            scope.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
            assert_eq!(cached_own_box(scope, element), CachedOwnBox::DisplayNone);
            for source in ["({})","Object.create(Element.prototype)","document","document.createTextNode('x')","document.createElement('style')","document.getElementById('svg')","new DOMParser().parseFromString('<style>p{color:red}</style>','text/html').querySelector('style')"] {
            let invalid=object(scope,source);assert_eq!(cached_own_box(scope,invalid),CachedOwnBox::Unknown,"{source}");
        }
            eval(scope,"document.getElementById('host').attachShadow({mode:'open'}).innerHTML='<style id=shadow>/* shadow */</style>';getComputedStyle(document.getElementById('s')).position");
            assert_eq!(
                cached_own_box(scope, element),
                CachedOwnBox::Unknown,
                "shadow composition is not admitted"
            );
        },
    );
}

#[cfg(feature = "host-internals")]
#[test]
fn cached_own_box_enters_foreign_owner_and_refuses_retired_contexts() {
    use crate::host_internals::{
        cached_own_box, current_document_id, retire_context, CachedOwnBox,
    };
    with_page(
        "<!doctype html><style id=main>/* main */</style>",
        |scope| {
            scope.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
            let main_id = current_document_id();
            let child = v8::Context::new(scope, Default::default());
            let held = {
                let scope = &mut v8::ContextScope::new(scope, child);
                crate::browser_env::install_independent_html_checked(
                    scope,
                    "<!doctype html><style id=child>/* child */</style>",
                );
                let element=object(scope,"getComputedStyle(document.getElementById('child')).position;document.getElementById('child')");
                v8::Global::new(scope, element)
            };
            let _main = crate::host_internals::enter_context_document(scope.get_current_context());
            let element = v8::Local::new(scope, &held);
            assert_eq!(cached_own_box(scope, element), CachedOwnBox::DisplayNone);
            assert_eq!(current_document_id(), main_id);
            retire_context(child);
            assert_eq!(cached_own_box(scope, element), CachedOwnBox::Unknown);
            assert_eq!(current_document_id(), main_id);
        },
    );
}

#[cfg(feature = "host-internals")]
#[test]
fn cached_own_box_refuses_active_script_effects_and_dynamic_owner_media() {
    use crate::host_internals::{cached_own_box, CachedOwnBox};
    with_page("<!doctype html><style media='(max-width:0px)'>style{display:block}</style><style id=s>/* module */</style>",|scope|{
        scope.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
        let element=object(scope,"getComputedStyle(document.getElementById('s')).position;document.getElementById('s')");
        assert_eq!(cached_own_box(scope,element),CachedOwnBox::Unknown);
    });
    with_page("<!doctype html><style id=s>/* module */</style>", |scope| {
        scope.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
        let element = object(
            scope,
            "getComputedStyle(document.getElementById('s')).position;document.getElementById('s')",
        );
        assert_eq!(cached_own_box(scope, element), CachedOwnBox::DisplayNone);
        eval(scope,"globalThis.effect=document.getElementById('s').animate({display:['none','block']},{duration:1000,fill:'both'});getComputedStyle(document.getElementById('s')).position");
        assert_eq!(cached_own_box(scope, element), CachedOwnBox::Unknown);
    });
}

#[cfg(feature = "host-internals")]
#[test]
fn cached_own_box_proofs_agree_with_independent_chrome159_geometry() {
    use crate::host_internals::{cached_own_box, CachedOwnBox};
    use sha2::Digest;
    let probe = include_str!("cached_own_box_probe.js");
    let control: serde_json::Value =
        serde_json::from_str(include_str!("cached_own_box_chrome159.json")).unwrap();
    assert_eq!(
        control["probeSha256"],
        format!("{:x}", sha2::Sha256::digest(probe.as_bytes()))
    );
    for case in control["result"].as_array().unwrap() {
        let html = format!(
            "<!doctype html><style>{}</style><body>{}",
            case["css"].as_str().unwrap(),
            case["html"].as_str().unwrap()
        );
        with_page(&html, |scope| {
            scope.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
            let element=object(scope,"getComputedStyle(document.getElementById('subject')).position;document.getElementById('subject')");
            let proven = cached_own_box(scope, element) == CachedOwnBox::DisplayNone;
            assert_eq!(
                proven,
                case["eligible"].as_bool().unwrap(),
                "{}",
                case["name"]
            );
            if proven {
                assert_eq!(case["display"], "none");
                assert_eq!(case["width"], 0);
                assert_eq!(case["height"], 0);
                assert_eq!(case["clientRects"], 0);
            }
        });
    }
}

#[cfg(feature = "host-internals")]
#[test]
fn document_checkpoint_preserves_detached_construction_and_rejects_connected_changes() {
    use crate::host_internals::document_checkpoint;
    with_page(
        "<!doctype html><main><input id=control><div id=anchor>old</div></main>",
        |scope| {
            let document = object(scope, "document");
            assert!(document_checkpoint(scope, document).is_none());
            scope.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
            let saved = document_checkpoint(scope, document).unwrap();
            eval(scope,"globalThis.anchor=document.getElementById('anchor');globalThis.control=document.getElementById('control')");
            let version = with_tree(|tree| tree.version).unwrap();
            eval(scope, "globalThis.held=[];for(let i=0;i<6;i++){const d=document.createElement('div'),input=document.createElement('input');d.className='MuiAutocomplete-inputRoot';d.style.width='100px';d.removeAttribute('hidden');d.textContent='detached';d.appendChild(input);d.appendChild(document.createElementNS('http://www.w3.org/2000/svg','svg'));input.defaultChecked=true;held.push(d)}");
            assert_eq!(document_checkpoint(scope, document), Some(saved));
            assert!(with_tree(|tree| tree.version).unwrap() > version);
            for action in [
                "anchor.style.width='360px'",
                "anchor.textContent='new'",
                "control.checked=true",
                "anchor.appendChild(held[0])",
                "held[0].remove()",
            ] {
                let before = document_checkpoint(scope, document).unwrap();
                eval(scope, action);
                assert_ne!(
                    document_checkpoint(scope, document),
                    Some(before),
                    "{action}"
                );
            }
            eval(scope,"Object.defineProperty(document,'ownerDocument',{get(){throw Error('guest getter')}});globalThis.getComputedStyle=()=>{throw Error('style')};globalThis.__layout=()=>{throw Error('layout')}");
            assert!(document_checkpoint(scope, document).is_some());
            for source in [
                "({})",
                "Object.create(Document.prototype)",
                "document.createElement('div')",
                "new DOMParser().parseFromString('<p>x</p>','text/html')",
            ] {
                let invalid = object(scope, source);
                assert!(document_checkpoint(scope, invalid).is_none(), "{source}");
            }
            let before = document_checkpoint(scope, document).unwrap();
            eval(scope, "anchor.attachShadow({mode:'open'})");
            assert_ne!(document_checkpoint(scope, document), Some(before));
            assert!(document_checkpoint(scope, document).is_some());
        },
    );
}

#[cfg(feature = "host-internals")]
#[test]
fn document_checkpoint_is_owned_by_exact_native_realm_and_refuses_retirement() {
    use crate::host_internals::{current_document_id, document_checkpoint, retire_context};
    with_page("<!doctype html><p>main</p>", |scope| {
        scope.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
        let main = object(scope, "document");
        let saved = document_checkpoint(scope, main).unwrap();
        let main_id = current_document_id();
        let child = v8::Context::new(scope, Default::default());
        let held = {
            let scope = &mut v8::ContextScope::new(scope, child);
            crate::browser_env::install_independent_html_checked(
                scope,
                "<!doctype html><p>child</p>",
            );
            let document = object(scope, "document");
            assert_ne!(document_checkpoint(scope, document), Some(saved));
            v8::Global::new(scope, document)
        };
        let _main = crate::host_internals::enter_context_document(scope.get_current_context());
        let document = v8::Local::new(scope, &held);
        let child_saved = document_checkpoint(scope, document).unwrap();
        assert_ne!(child_saved, saved);
        assert_eq!(current_document_id(), main_id);
        retire_context(child);
        assert!(document_checkpoint(scope, document).is_none());
        assert_eq!(current_document_id(), main_id);
        assert_eq!(document_checkpoint(scope, main), Some(saved));
    });
}

#[cfg(feature = "host-internals")]
#[test]
fn document_checkpoint_tracks_open_closed_nested_shadow_and_slot_mutations() {
    use crate::host_internals::document_checkpoint;
    for mode in ["open", "closed"] {
        with_page(
            "<!doctype html><section id=host><span id=light slot=one>light</span></section>",
            |scope| {
                scope.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
                let document = object(scope, "document");
                eval(scope,&format!("globalThis.host=document.getElementById('host');globalThis.light=document.getElementById('light');globalThis.root=host.attachShadow({{mode:'{mode}'}});root.innerHTML='<slot name=one></slot><section id=nested></section>';globalThis.nested=root.querySelector('#nested').attachShadow({{mode:'closed'}});nested.innerHTML='<input id=check><b id=text>x</b>';globalThis.check=nested.querySelector('#check');globalThis.text=nested.querySelector('#text')"));
                let saved = document_checkpoint(scope, document).unwrap();
                let version = with_tree(|tree| tree.version).unwrap();
                eval(scope,"globalThis.detached=[];for(let i=0;i<6;i++){const d=document.createElement('div');d.style.width='100px';d.textContent='unrelated';d.appendChild(document.createElementNS('http://www.w3.org/2000/svg','svg'));detached.push(d)}");
                assert_eq!(document_checkpoint(scope, document), Some(saved), "{mode}");
                assert!(with_tree(|tree| tree.version).unwrap() > version);
                for action in [
                    "text.textContent='new'",
                    "text.style.width='20px'",
                    "check.checked=true",
                    "light.slot='two'",
                    "root.querySelector('slot').name='two'",
                    "nested.appendChild(detached[0])",
                    "host.remove()",
                ] {
                    let before = document_checkpoint(scope, document).unwrap();
                    eval(scope, action);
                    assert_ne!(
                        document_checkpoint(scope, document),
                        Some(before),
                        "{mode}: {action}"
                    );
                }
                let saved = document_checkpoint(scope, document).unwrap();
                eval(scope, "text.style.width='40px';check.checked=false");
                assert_eq!(
                    document_checkpoint(scope, document),
                    Some(saved),
                    "detached nested shadow changes"
                );
                eval(scope, "document.body.appendChild(host)");
                assert_ne!(document_checkpoint(scope, document), Some(saved));
                let saved = document_checkpoint(scope, document).unwrap();
                eval(
                    scope,
                    "document.implementation.createHTMLDocument('other').adoptNode(host)",
                );
                assert_ne!(
                    document_checkpoint(scope, document),
                    Some(saved),
                    "adoption removes connected shadow host"
                );
            },
        );
    }
}

#[cfg(feature = "host-internals")]
#[test]
fn active_view_transition_evidence_is_private_and_fail_closed() {
    use crate::host_internals as host;
    with_page("<!doctype html><div id=a></div><div id=b></div>", |scope| {
        let doc = object(scope, "document");
        let a = object(scope, "document.getElementById('a')");
        let b = object(scope, "document.getElementById('b')");
        let fake = object(scope, "new Proxy(document, {get(){throw Error('trap')}})");
        assert_eq!(host::has_active_view_transition(scope, doc), Some(false));
        assert_eq!(host::has_active_view_transition(scope, a), Some(false));
        assert_eq!(host::has_active_view_transition(scope, fake), None);
        let text = object(scope, "document.createTextNode('x')");
        assert_eq!(host::has_active_view_transition(scope, text), None);
        eval(scope, "globalThis.vt=document.getElementById('a').startViewTransition(()=>{}); vt.ready.catch(()=>{}); Object.defineProperty(Element.prototype,'activeViewTransition',{get(){throw Error('guest getter')}}); Object.defineProperty(Document.prototype,'activeViewTransition',{get(){throw Error('guest getter')}})");
        assert_eq!(host::has_active_view_transition(scope, doc), Some(true));
        assert_eq!(host::has_active_view_transition(scope, a), Some(true));
        assert_eq!(host::has_active_view_transition(scope, b), Some(false));
        eval(scope, "document.getElementById('a').remove()");
        assert_eq!(host::has_active_view_transition(scope, doc), Some(true));
        eval(scope, "vt.skipTransition()");
        assert_eq!(host::has_active_view_transition(scope, doc), Some(false));
        eval(
            scope,
            "globalThis.vt2=document.startViewTransition(()=>{}); vt2.ready.catch(()=>{})",
        );
        assert_eq!(host::has_active_view_transition(scope, doc), Some(true));
        let root = object(scope, "document.documentElement");
        assert_eq!(host::has_active_view_transition(scope, root), Some(true));
        eval(
            scope,
            "globalThis.vt3=document.startViewTransition(()=>{}); vt3.ready.catch(()=>{})",
        );
        assert_eq!(host::has_active_view_transition(scope, doc), Some(true));
        eval(scope, "vt2.skipTransition()");
        assert_eq!(host::has_active_view_transition(scope, doc), Some(true));
        eval(scope, "vt3.skipTransition()");
        assert_eq!(host::has_active_view_transition(scope, doc), Some(false));
    });
}

#[cfg(feature = "host-internals")]
#[test]
fn active_view_transition_evidence_rejects_foreign_and_retired_documents() {
    use crate::host_internals as host;
    with_page("<!doctype html><p>main</p>", |scope| {
        let main = object(scope, "document");
        let child = v8::Context::new(scope, Default::default());
        let held = {
            let scope = &mut v8::ContextScope::new(scope, child);
            crate::browser_env::install_independent_html_checked(
                scope,
                "<!doctype html><p>child</p>",
            );
            let document = object(scope, "document");
            v8::Global::new(scope, document)
        };
        let foreign = v8::Local::new(scope, &held);
        assert_eq!(host::has_active_view_transition(scope, main), Some(false));
        assert_eq!(host::has_active_view_transition(scope, foreign), None);
        {
            let _child = host::enter_document_of(scope, foreign);
            assert_eq!(
                host::has_active_view_transition(scope, foreign),
                Some(false)
            );
            assert_eq!(host::has_active_view_transition(scope, main), None);
        }
        host::retire_context(child);
        let _child = host::enter_document_of(scope, foreign);
        assert_eq!(host::has_active_view_transition(scope, foreign), None);
    });
}

#[cfg(feature = "host-internals")]
#[test]
fn active_view_transition_evidence_refuses_unavailable_and_termination() {
    use crate::host_internals as host;
    with_page("<!doctype html>", |scope| {
        let doc = object(scope, "document");
        DOM.with(|dom| dom.borrow_mut().as_mut().unwrap().view_transitions.ready = false);
        assert_eq!(host::has_active_view_transition(scope, doc), None);
        DOM.with(|dom| dom.borrow_mut().as_mut().unwrap().view_transitions.ready = true);
        let code = v8::String::new(scope, "0").unwrap();
        let script = v8::Script::compile(scope, code, None).unwrap();
        let tc = std::pin::pin!(v8::TryCatch::new(scope));
        let tc = &mut tc.init();
        tc.terminate_execution();
        assert!(script.run(tc).is_none());
        assert!(tc.is_execution_terminating());
        assert_eq!(host::has_active_view_transition(tc, doc), None);
        tc.cancel_terminate_execution();
        assert_eq!(host::has_active_view_transition(tc, doc), Some(false));
    });
}

#[test]
fn canvas_pattern_checks_image_source_brands_across_realms() {
    with_page("<!doctype html><body></body>", |scope| {
        let source = v8::Object::new(scope);
        set_canvas_image_source_state(scope, source, CanvasImageSourceState::ImageBitmap);
        let global = scope.get_current_context().global(scope);
        let key = v8::String::new(scope, "hostImageSource").unwrap();
        global.set(scope, key.into(), source.into());
        let answer = json(
            scope,
            r#"(() => {
          const ctx=document.createElement('canvas').getContext('2d');
          const frame=document.createElement('iframe');document.body.append(frame);
          const foreign=frame.contentDocument.createElement('canvas');Object.setPrototypeOf(foreign,null);
          const spoof=Object.create(HTMLCanvasElement.prototype);let reads=0;
          Object.defineProperty(spoof,'localName',{get(){reads++;throw Error('spoof')}});
          const css=CSSStyleValue.parse('background-image','url("test.png")');
          const values=[()=>{},{},spoof,document.createElement('div'),document.createElement('canvas'),foreign,
            document.createElement('img'),document.createElement('video'),document.createElementNS('http://www.w3.org/2000/svg','image'),css,hostImageSource];
          const result=values.map(value=>{try{ctx.createPattern(value,'bad');return 'ok'}catch(e){return e.name}});
          return [result,reads,!('__nativeCanvasImageSourceBrand' in globalThis),!('__typedOmNative' in globalThis)];
        })()"#,
        );
        assert_eq!(
            answer,
            r#"[["TypeError","TypeError","TypeError","TypeError","SyntaxError","SyntaxError","SyntaxError","SyntaxError","SyntaxError","SyntaxError","SyntaxError"],0,true,true]"#
        );
        let answer = json(
            scope,
            r#"(() => {
          const ctx=document.createElement('canvas').getContext('2d');
          const canvas=document.createElement('canvas');canvas.width=2;canvas.height=2;
          const pattern=ctx.createPattern(canvas,'repeat');ctx.fillStyle=pattern;
          const hostPattern=ctx.createPattern(hostImageSource,'repeat');ctx.fillStyle=hostPattern;
          return [pattern instanceof CanvasPattern,hostPattern instanceof CanvasPattern,ctx.fillStyle===hostPattern];
        })()"#,
        );
        assert_eq!(answer, "[true,true,true]");
    });
}

#[test]
fn canvas_pattern_borrowed_cross_realm_receiver_keeps_brand_and_realms() {
    with_page("<!doctype html><body></body>", |scope| {
        let answer = json(
            scope,
            r#"(()=>{
          const frame=document.createElement('iframe');document.body.append(frame);const w=frame.contentWindow;
          const a=document.createElement('canvas'),b=w.document.createElement('canvas'),x=a.getContext('2d'),y=b.getContext('2d'),source=document.createElement('canvas');
          const foreign=y.createPattern,local=x.createPattern,out=[];
          for(const [fn,receiver] of [[foreign,x],[local,y],[foreign,{}]])try{const p=fn.call(receiver,source,'repeat');out.push([p instanceof w.CanvasPattern,p instanceof CanvasPattern])}catch(e){out.push(e.name)}
          for(const [fn,receiver] of [[foreign,x],[local,y]])try{fn.call(receiver,{},'repeat')}catch(e){out.push([e instanceof w.TypeError,e instanceof TypeError])}
          return out;
        })()"#,
        );
        assert_eq!(
            answer,
            r#"[[false,true],[true,false],"TypeError",[true,false],[false,true]]"#
        );
    });
}

#[test]
fn canvas_pattern_borrowed_receiver_checks_adoption_and_poisoning() {
    let answer = canvas_host_probe(
        r#"(()=>{
      const source=document.createElement('canvas');source.width=source.height=1;
      source.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray([1,2,3,255]),1,1),0,0);
      const target=document.createElement('canvas'),ctx=target.getContext('2d');
      const frame=document.createElement('iframe');document.body.append(frame);const foreign=frame.contentDocument.createElement('canvas').getContext('2d').createPattern;
      let reads=0,created,pattern;const poison=()=>{reads++;throw Error('poison')};
      for(const name of ['owner','make'])Object.defineProperty(Object.prototype,name,{configurable:true,get:poison});
      try{pattern=foreign.call(ctx,source,'repeat');created=pattern instanceof CanvasPattern}finally{for(const name of ['owner','make'])delete Object.prototype[name]}
      ctx.fillStyle=pattern;ctx.fillRect(0,0,1,1);const rgba=JSON.parse(__canvasRestoreHost.snapshotJSON(ctx))[0][2].__canvasPattern.rgba;target.width=2;
      frame.contentDocument.adoptNode(target);ctx.fillStyle=foreign.call(ctx,source,'repeat');ctx.fillRect(0,0,1,1);document.adoptNode(target);
      let blocked=false;try{__canvasRestoreHost.snapshotJSON(ctx)}catch(e){blocked=e.name==='NotSupportedError'}
      return [created,reads,blocked,rgba];
    })()"#,
    );
    assert_eq!(answer, r#"[true,0,true,[1,2,3,255]]"#);
}

#[test]
fn canvas_pattern_cross_realm_brand_and_pixel_origin() {
    let answer = canvas_host_probe(
        r#"(()=>{
      const frame=document.createElement('iframe');document.body.append(frame);const w=frame.contentWindow;
      const src=document.createElement('canvas');src.width=src.height=1;
      src.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray([1,2,3,255]),1,1),0,0);
      const target=document.createElement('canvas'),ctx=target.getContext('2d'),parent=ctx.createPattern(src,'repeat');
      const foreignCanvas=w.document.createElement('canvas'),foreign=foreignCanvas.getContext('2d');document.adoptNode(foreignCanvas);
      const child=foreign.createPattern(src,'repeat');let errors=[];
      try{w.CanvasPattern.prototype.setTransform.call(parent,{a:2})}catch(e){errors.push(e.name)}
      try{CanvasPattern.prototype.setTransform.call(child,{a:3})}catch(e){errors.push(e.name)}
      ctx.fillStyle=child;const accepted=ctx.fillStyle===child;foreign.fillStyle=parent;const reverse=foreign.fillStyle===parent;
      ctx.fillRect(0,0,1,1);const record=JSON.parse(__canvasRestoreHost.snapshotJSON(ctx))[0][2].__canvasPattern;
      let spoof=false;try{CanvasPattern.prototype.setTransform.call(Object.create(CanvasPattern.prototype),{})}catch(e){spoof=e instanceof TypeError}
      const foreignSource=w.document.createElement('canvas'),foreignTarget=w.document.createElement('canvas').getContext('2d');
      foreignSource.width=foreignSource.height=1;const isolated=foreignTarget.createPattern(foreignSource,'repeat');
      const other=document.createElement('canvas').getContext('2d');other.fillStyle=isolated;other.fillRect(0,0,1,1);let blocked=false;
      try{__canvasRestoreHost.snapshotJSON(other)}catch(e){blocked=e.name==='NotSupportedError'}
      return [accepted,reverse,errors,record.rgba,record.transform,spoof,blocked];
    })()"#,
    );
    assert_eq!(
        answer,
        r#"[true,true,[],[1,2,3,255],[3,0,0,1,0,0],true,true]"#
    );
}

#[test]
fn canvas_pattern_converts_repetition_before_source_state_checks() {
    with_page("<!doctype html><body></body>", |scope| {
        let global = scope.get_current_context().global(scope);
        for (name, state) in [
            (
                "emptyOffscreen",
                CanvasImageSourceState::EmptyOffscreenCanvas,
            ),
            ("closedFrame", CanvasImageSourceState::ClosedVideoFrame),
            ("closedBitmap", CanvasImageSourceState::DetachedImageBitmap),
        ] {
            let object = v8::Object::new(scope);
            set_canvas_image_source_state(scope, object, state);
            let key = v8::String::new(scope, name).unwrap();
            global.set(scope, key.into(), object.into());
        }
        let answer = json(
            scope,
            r#"(()=>{
          const ctx=document.createElement('canvas').getContext('2d'),zero=document.createElement('canvas');zero.width=0;
          const out=[];for(const image of [zero,emptyOffscreen,closedFrame,closedBitmap,{}])for(const rep of ['bad',Symbol('x'),{toString(){throw Error('marker')}}]){
            try{ctx.createPattern(image,rep);out.push('ok')}catch(e){out.push(e.message==='marker'?'marker':e.name)}
          }return out;
        })()"#,
        );
        assert_eq!(
            answer,
            r#"["InvalidStateError","TypeError","marker","InvalidStateError","TypeError","marker","InvalidStateError","TypeError","marker","InvalidStateError","TypeError","marker","TypeError","TypeError","TypeError"]"#
        );
    });
}

#[test]
fn canvas_pattern_rechecks_source_after_repetition_conversion() {
    let answer = canvas_host_probe(
        r#"(()=>{
      const host=__canvasRestoreHost,ctx=document.createElement('canvas').getContext('2d'),out=[];
      for(const [initial,closed] of [['image-bitmap','detached-image-bitmap'],['offscreen-canvas','empty-offscreen-canvas'],['video-frame','closed-video-frame']]){
        const source={};host.setImageSourceState(source,initial);
        try{ctx.createPattern(source,{toString(){host.setImageSourceState(source,closed);return 'repeat'}});out.push('ok')}catch(e){out.push(e.name)}
      }
      const source=document.createElement('canvas');source.width=1;
      try{ctx.createPattern(source,{toString(){source.width=0;return 'repeat'}});out.push('ok')}catch(e){out.push(e.name)}
      return out;
    })()"#,
    );
    assert_eq!(
        answer,
        r#"["InvalidStateError","InvalidStateError","InvalidStateError","InvalidStateError"]"#
    );
}

#[test]
fn canvas_pattern_checks_image_readiness_and_canvas_size() {
    with_page("<!doctype html><body></body>", |scope| {
        let document = object(scope, "document");
        let record = get_interface_record(scope, document)
            .unwrap()
            .to_object(scope)
            .unwrap();
        let key = v8::String::new(scope, "imageHost").unwrap();
        let host = record.get(scope, key.into()).unwrap();
        let global = scope.get_current_context().global(scope);
        let key = v8::String::new(scope, "imageHostForPatternTest").unwrap();
        global.set(scope, key.into(), host);
        let result = json(
            scope,
            r#"(() => {
          const ctx=document.createElement('canvas').getContext('2d');
          const frame=document.createElement('iframe');document.body.append(frame);
          const img=frame.contentDocument.createElement('img');
          const result=[];
          const probe=(source,rep='repeat')=>{try {const p=ctx.createPattern(source,rep);return p===null?'null':p instanceof CanvasPattern?'pattern':'other'} catch(e){return e.name}};
          result.push(probe(img),probe(img,'bad'));
          imageHostForPatternTest.setState(img,{complete:false,currentSrc:'x'});result.push(probe(img));
          imageHostForPatternTest.setState(img,{complete:true,naturalWidth:0,naturalHeight:0,currentSrc:'x'});result.push(probe(img));
          imageHostForPatternTest.setState(img,{complete:true,naturalWidth:3,naturalHeight:2,currentSrc:'x'});result.push(probe(img));
          const canvas=frame.contentDocument.createElement('canvas');canvas.width=0;result.push(probe(canvas),probe(canvas,'bad'));
          canvas.width=2;canvas.height=0;result.push(probe(canvas));canvas.height=2;result.push(probe(canvas));
          return result;
        })()"#,
        );
        assert_eq!(
            result,
            r#"["null","SyntaxError","null","InvalidStateError","pattern","InvalidStateError","InvalidStateError","InvalidStateError","pattern"]"#
        );
    });
}

#[test]
fn canvas_pattern_host_lifecycle_keeps_private_brand() {
    with_page("<!doctype html><body></body>", |scope| {
        let template = v8::ObjectTemplate::new(scope);
        template.set_internal_field_count(1);
        let source = template.new_instance(scope).unwrap();
        let global = scope.get_current_context().global(scope);
        let key = v8::String::new(scope, "hostImageLifecycle").unwrap();
        global.set(scope, key.into(), source.into());
        let probe = |scope: &mut v8::PinScope| {
            json(
                scope,
                r#"(() => {
          const ctx=document.createElement('canvas').getContext('2d');
          const run=(source,rep)=>{try {let p=ctx.createPattern(source,rep);return p===null?'null':'pattern'}catch(e){return e.name+': '+e.message}};
          return [run(hostImageLifecycle,'repeat'),run(hostImageLifecycle,'bad'),run(Object.create(hostImageLifecycle),'repeat')];
        })()"#,
            )
        };
        let foreign = object(scope, "(() => {const f=document.createElement('iframe');document.body.append(f);globalThis.foreignHostImage=new f.contentWindow.Object();return foreignHostImage})()");
        set_canvas_image_source_state(scope, foreign, CanvasImageSourceState::ImageBitmap);
        assert_eq!(json(scope, "document.createElement('canvas').getContext('2d').createPattern(foreignHostImage,'repeat') instanceof CanvasPattern"), "true");
        set_canvas_image_source_state(scope, source, CanvasImageSourceState::ImageBitmap);
        let open = probe(scope);
        assert!(open.starts_with(r#"["pattern","SyntaxError:"#), "{open}");
        assert!(open.contains("TypeError:"), "{open}");
        set_canvas_image_source_state(scope, source, CanvasImageSourceState::DetachedImageBitmap);
        let detached = probe(scope);
        assert!(detached.contains("InvalidStateError: Failed to execute 'createPattern' on 'CanvasRenderingContext2D': The image source is detached"), "{detached}");
        assert_eq!(detached.matches("InvalidStateError:").count(), 2);
        set_canvas_image_source_state(scope, source, CanvasImageSourceState::VideoFrame);
        assert!(probe(scope).starts_with(r#"["pattern","SyntaxError:"#));
        set_canvas_image_source_state(scope, source, CanvasImageSourceState::ClosedVideoFrame);
        let closed = probe(scope);
        assert!(
            closed.contains("The VideoFrame has been closed"),
            "{closed}"
        );
        assert_eq!(closed.matches("InvalidStateError:").count(), 2);
        let svg = object(scope, "globalThis.hostSvgImage = document.createElementNS('http://www.w3.org/2000/svg','image'); hostSvgImage");
        let svg_probe = |scope: &mut v8::PinScope| {
            json(
                scope,
                r#"(() => {const c=document.createElement('canvas').getContext('2d');const run=rep=>{try {const p=c.createPattern(hostSvgImage,rep);return p===null?'null':'pattern'}catch(e){return e.name}};return [run('repeat'),run('bad')]})()"#,
            )
        };
        assert_eq!(svg_probe(scope), r#"["null","SyntaxError"]"#);
        set_canvas_image_source_state(scope, svg, CanvasImageSourceState::LoadingSvgImage);
        assert_eq!(svg_probe(scope), r#"["null","SyntaxError"]"#);
        set_canvas_image_source_state(scope, svg, CanvasImageSourceState::SvgImage);
        assert_eq!(svg_probe(scope), r#"["pattern","SyntaxError"]"#);
        set_canvas_image_source_state(scope, svg, CanvasImageSourceState::BrokenSvgImage);
        assert_eq!(svg_probe(scope), r#"["InvalidStateError","SyntaxError"]"#);
        set_canvas_image_source_state(scope, source, CanvasImageSourceState::OffscreenCanvas);
        assert!(probe(scope).starts_with(r#"["pattern","SyntaxError:"#));
        set_canvas_image_source_state(scope, source, CanvasImageSourceState::EmptyOffscreenCanvas);
        let empty = probe(scope);
        assert!(
            empty.contains("OffscreenCanvas element with a width or height of 0"),
            "{empty}"
        );
        assert_eq!(empty.matches("InvalidStateError:").count(), 2);
        assert_eq!(
            json(
                scope,
                r#"(() => {const c=document.createElement('canvas').getContext('2d');return c.createPattern(document.createElementNS('http://www.w3.org/2000/svg','image'),'repeat')===null})()"#
            ),
            "true"
        );
    });
}

#[test]
fn canvas_host_private_source_updates_validate_svg_and_lifecycle() {
    let answer = canvas_host_probe(
        r#"(() => {
      const host=__canvasRestoreHost, ctx=document.createElement('canvas').getContext('2d');
      const frame=document.createElement('iframe');document.body.append(frame);
      const svg=frame.contentDocument.createElementNS('http://www.w3.org/2000/svg','image');
      const fake=Object.create(SVGImageElement.prototype);
      let reads=0;Object.defineProperty(fake,'localName',{get(){reads++;throw Error('guest')}});
      const source={};
      const pattern=(v,rep='repeat')=>{try {const result=ctx.createPattern(v,rep);return result===null?'null':'pattern'}catch(e){return e.name}};
      const initial=pattern(svg);
      const invalid=[host.setImageSourceState(fake,'svg-image'),host.setImageSourceState(svg,'not-a-state'),host.setImageSourceState(null,'svg-image')];
      host.setImageSourceState(svg,'loading-svg-image');const loading=pattern(svg);
      host.setImageSourceState(svg,'svg-image');const loaded=pattern(svg);
      host.setImageSourceState(svg,'broken-svg-image');const broken=pattern(svg),badRep=pattern(svg,'bad');
      host.setImageSourceState(source,'video-frame');const open=pattern(source);
      host.setImageSourceState(source,'closed-video-frame');const closed=pattern(source),forged=pattern(Object.create(source));
      return [initial,invalid.map(x=>x===undefined),loading,loaded,broken,badRep,open,closed,forged,reads,!('__nativeCanvasHostSetSourceState' in globalThis)];
    })()"#,
    );
    assert_eq!(
        answer,
        r#"["null",[true,true,true],"null","pattern","InvalidStateError","SyntaxError","pattern","InvalidStateError","TypeError",0,true]"#
    );
}

#[test]
fn canvas_pattern_log_captures_pixels_and_transforms_at_each_draw() {
    let answer = canvas_host_probe(
        r#"(() => {
      const host=__canvasRestoreHost,src=document.createElement('canvas'),out=document.createElement('canvas');
      src.width=1;src.height=1;const a=src.getContext('2d'),b=out.getContext('2d');
      const image=new ImageData(new Uint8ClampedArray([255,0,0,255]),1,1);a.putImageData(image,0,0);
      const pat=b.createPattern(src,'repeat-x');image.data[0]=0;a.putImageData(new ImageData(new Uint8ClampedArray([0,0,255,255]),1,1),0,0);
      pat.setTransform({a:2,d:3,e:4});b.fillStyle=pat;b.fillRect(0,0,2,2);
      pat.setTransform({m11:1,m22:1,m41:7});b.imageSmoothingEnabled=false;b.imageSmoothingQuality='high';b.fillRect(1,1,1,1);
      const rows=JSON.parse(host.snapshotJSON(b)).filter(x=>x[0]==='fillRect');
      return rows.map(x=>x[2].__canvasPattern);
    })()"#,
    );
    assert_eq!(
        answer,
        r#"[{"width":1,"height":1,"rgba":[255,0,0,255],"repetition":"repeat-x","transform":[2,0,0,3,4,0],"smoothing":true,"smoothingQuality":"low"},{"width":1,"height":1,"rgba":[255,0,0,255],"repetition":"repeat-x","transform":[1,0,0,1,7,0],"smoothing":false,"smoothingQuality":"high"}]"#
    );
}

#[test]
fn canvas_pattern_snapshot_replays_chrome_pixels_end_to_end() {
    // Chrome fixture cases 0 and 144, stored inline for packaged-crate tests.
    for (index, rgba) in [
        (0, "[255,0,0,255,0,255,0,255,0,0,255,255,255,255,0,255]"),
        (
            144,
            "[137,31,213,1,16,128,255,63,254,1,7,128,22,153,220,254]",
        ),
    ] {
        let source = format!(
            r#"(()=>{{
          const src=document.createElement('canvas');src.width=src.height=2;
          src.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray({rgba}),2,2),0,0);
          const dst=document.createElement('canvas');dst.width=6;dst.height=4;const ctx=dst.getContext('2d');
          ctx.imageSmoothingEnabled=false;ctx.fillStyle=ctx.createPattern(src,'repeat');ctx.fillRect(0,0,6,4);
          return __canvasRestoreHost.snapshotJSON(ctx);
        }})()"#
        );
        let snapshot = canvas_host_probe(&source);
        let ops: String = serde_json::from_str(&snapshot).unwrap();
        let expected: &[u8] = match index {
            0 => &[
                255, 0, 0, 255, 0, 255, 0, 255, 255, 0, 0, 255, 0, 255, 0, 255, 255, 0, 0, 255, 0,
                255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 255, 0,
                0, 255, 255, 255, 255, 0, 255, 255, 0, 0, 255, 0, 255, 0, 255, 255, 0, 0, 255, 0,
                255, 0, 255, 255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 255, 0,
                0, 255, 255, 255, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 255,
            ],
            144 => &[
                255, 0, 255, 1, 16, 130, 255, 63, 255, 0, 255, 1, 16, 130, 255, 63, 255, 0, 255, 1,
                16, 130, 255, 63, 253, 2, 8, 128, 22, 153, 220, 254, 253, 2, 8, 128, 22, 153, 220,
                254, 253, 2, 8, 128, 22, 153, 220, 254, 255, 0, 255, 1, 16, 130, 255, 63, 255, 0,
                255, 1, 16, 130, 255, 63, 255, 0, 255, 1, 16, 130, 255, 63, 253, 2, 8, 128, 22,
                153, 220, 254, 253, 2, 8, 128, 22, 153, 220, 254, 253, 2, 8, 128, 22, 153, 220,
                254,
            ],
            _ => unreachable!(),
        };
        assert_eq!(
            turbo_dom_raster::canvas_ops_rgba(6, 4, &ops).unwrap(),
            expected,
            "case {index}"
        );
    }
}

#[test]
fn canvas_pattern_nearest_double_replays_snapshot() {
    let snapshot = canvas_host_probe(
        r#"(() => {
      const src=document.createElement('canvas');src.width=2;src.height=1;
      src.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray([255,0,0,255,0,0,255,255]),2,1),0,0);
      const dst=document.createElement('canvas');dst.width=4;dst.height=1;
      const ctx=dst.getContext('2d');ctx.imageSmoothingEnabled=false;
      const pattern=ctx.createPattern(src,'repeat');pattern.setTransform({a:2,d:2});
      ctx.fillStyle=pattern;ctx.fillRect(0,0,4,1);
      return __canvasRestoreHost.snapshotJSON(ctx);
    })()"#,
    );
    let ops: String = serde_json::from_str(&snapshot).unwrap();
    assert_eq!(
        turbo_dom_raster::canvas_ops_rgba(4, 1, &ops).unwrap(),
        [255, 0, 0, 255, 255, 0, 0, 255, 0, 0, 255, 255, 0, 0, 255, 255]
    );
}

#[test]
fn canvas_pattern_nearest_quarter_turn_replays_snapshot() {
    let snapshot = canvas_host_probe(
        r#"(() => {
      const src=document.createElement('canvas');src.width=2;src.height=1;
      src.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray([255,0,0,255,0,0,255,255]),2,1),0,0);
      const dst=document.createElement('canvas');dst.width=1;dst.height=2;
      const ctx=dst.getContext('2d');ctx.imageSmoothingEnabled=false;
      const pattern=ctx.createPattern(src,'repeat');pattern.setTransform({a:0,b:1,c:-1,d:0,e:1});
      ctx.fillStyle=pattern;ctx.fillRect(0,0,1,2);
      return __canvasRestoreHost.snapshotJSON(ctx);
    })()"#,
    );
    let ops: String = serde_json::from_str(&snapshot).unwrap();
    assert_eq!(
        turbo_dom_raster::canvas_ops_rgba(1, 2, &ops).unwrap(),
        [255, 0, 0, 255, 0, 0, 255, 255]
    );
}

#[test]
fn canvas_pattern_log_refuses_unknown_pixels_and_recovers_after_upload() {
    let answer = canvas_host_probe(
        r#"(() => {
      const host=__canvasRestoreHost,src=document.createElement('canvas'),out=document.createElement('canvas');
      src.width=1;src.height=1;const a=src.getContext('2d'),b=out.getContext('2d');a.fillRect(.5,0,1,1);
      b.fillStyle=b.createPattern(src,'repeat');b.fillRect(0,0,1,1);let unavailable;
      try{host.snapshotJSON(b)}catch(e){unavailable=e.name}
      out.width=2;a.putImageData(new ImageData(new Uint8ClampedArray([2,4,6,255]),1,1),0,0);
      b.fillStyle=b.createPattern(src,'no-repeat');b.fillRect(0,0,1,1);
      const rows=JSON.parse(host.snapshotJSON(b));return [unavailable,rows.at(-1)[2].__canvasPattern.rgba];
    })()"#,
    );
    assert_eq!(answer, r#"["NotSupportedError",[2,4,6,255]]"#);
}

#[test]
fn canvas_pattern_captures_foreign_canvas_and_checks_transform_aliases() {
    let answer = canvas_host_probe(
        r#"(() => {
      const host=__canvasRestoreHost,frame=document.createElement('iframe');document.body.append(frame);
      const source=frame.contentDocument.createElement('canvas');source.width=source.height=1;
      source.getContext('2d').putImageData(new frame.contentWindow.ImageData(new frame.contentWindow.Uint8ClampedArray([1,2,3,255]),1,1),0,0);
      const canvas=document.createElement('canvas'),ctx=canvas.getContext('2d'),foreign=ctx.createPattern(source,'repeat');
      ctx.fillStyle=foreign;ctx.fillRect(0,0,1,1);let unavailable=false;try{host.snapshotJSON(ctx)}catch(e){unavailable=e.name==='NotSupportedError'}
      const same=document.createElement('canvas');same.width=same.height=1;
      same.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray([1,2,3,255]),1,1),0,0);
      const target=document.createElement('canvas').getContext('2d'),pattern=target.createPattern(same,'repeat');
      let mismatch=false;try{pattern.setTransform({a:2,m11:3})}catch(e){mismatch=e instanceof TypeError}
      pattern.setTransform({a:4,m11:4});pattern.setTransform({a:NaN,m11:NaN});target.fillStyle=pattern;target.fillRect(0,0,1,1);
      const record=JSON.parse(host.snapshotJSON(target))[0][2].__canvasPattern;
      return [unavailable,mismatch,record.rgba,record.transform];
    })()"#,
    );
    assert_eq!(answer, r#"[true,true,[1,2,3,255],[4,0,0,1,0,0]]"#);
}

#[test]
fn canvas_pattern_host_rgba_source_is_copied_and_survives_close() {
    let answer = canvas_host_probe(
        r#"(() => {
      const host=__canvasRestoreHost,frame=document.createElement('iframe');document.body.append(frame);
      const source=new frame.contentWindow.Object(),canvas=document.createElement('canvas'),ctx=canvas.getContext('2d');
      const raw=new Uint8Array([10,20,30,255]);host.setImageSourceState(source,'video-frame');
      const stored=host.setImageSourcePixels(source,1,1,raw),pat=ctx.createPattern(source,'repeat');raw[0]=200;
      host.setImageSourceState(source,'closed-video-frame');const refused=host.setImageSourcePixels(source,1,1,raw)===false;
      ctx.fillStyle=pat;ctx.fillRect(0,0,1,1);const pattern=JSON.parse(host.snapshotJSON(ctx))[0][2].__canvasPattern;
      const other={};host.setImageSourceState(other,'image-bitmap');let lengthError=false,kindError=false,budgetError=false;
      try{host.setImageSourcePixels(other,1,1,new Uint8Array(3))}catch(e){lengthError=e instanceof TypeError}
      try{host.setImageSourcePixels(other,1,1,{length:4})}catch(e){kindError=e instanceof TypeError}
      try{host.setImageSourcePixels(other,2048,2048,new Uint8Array(1))}catch(e){budgetError=e instanceof RangeError}
      return [stored,refused,pattern.rgba,lengthError,kindError,budgetError,!('__nativeCanvasHostPixelRecord' in globalThis)];
    })()"#,
    );
    assert_eq!(answer, r#"[true,true,[10,20,30,255],true,true,true,true]"#);
}

#[test]
fn canvas_pattern_unused_style_does_not_block_unrelated_operations() {
    let answer = canvas_host_probe(
        r#"(() => {
      const host=__canvasRestoreHost,src=document.createElement('canvas'),out=document.createElement('canvas');
      src.width=1;src.height=1;src.getContext('2d').fillRect(.5,0,1,1);
      const ctx=out.getContext('2d'),pattern=ctx.createPattern(src,'repeat');ctx.fillStyle=pattern;
      ctx.beginPath();for(let i=0;i<20;i++)ctx.lineTo(i,0);ctx.stroke();
      const first=JSON.parse(host.snapshotJSON(ctx));
      const omitted=first.every(row=>row[2]===null);let fillError;
      ctx.fill();try{host.snapshotJSON(ctx)}catch(e){fillError=e.name}
      out.width=2;ctx.strokeStyle=pattern;ctx.fillStyle='red';ctx.fillRect(0,0,1,1);
      const second=JSON.parse(host.snapshotJSON(ctx));let strokeError;
      ctx.strokeRect(0,0,1,1);try{host.snapshotJSON(ctx)}catch(e){strokeError=e.name}
      return [omitted,fillError,second[0][3]===null,strokeError];
    })()"#,
    );
    assert_eq!(
        answer,
        r#"[true,"NotSupportedError",true,"NotSupportedError"]"#
    );
}

#[test]
fn canvas_pattern_html_image_pixels_follow_host_state_across_realms() {
    with_page("<!doctype html><body></body>", |scope| {
        let document = object(scope, "document");
        let record = get_interface_record(scope, document)
            .unwrap()
            .to_object(scope)
            .unwrap();
        let global = scope.get_current_context().global(scope);
        for (name, alias) in [
            ("canvasHost", "__canvasImageTest"),
            ("imageHost", "__imageStateTest"),
        ] {
            let key = v8::String::new(scope, name).unwrap();
            let value = record.get(scope, key.into()).unwrap();
            let key = v8::String::new(scope, alias).unwrap();
            global.set(scope, key.into(), value);
        }
        let actual = json(
            scope,
            r#"(() => {
          const c=__canvasImageTest,h=__imageStateTest,frame=document.createElement('iframe');document.body.append(frame);
          const img=document.createElement('img'),ctx=document.createElement('canvas').getContext('2d');
          const raw=new Uint8Array([9,8,7,255]);
          const denied=c.setImageSourcePixels(img,1,1,raw)===false;
          h.setState(img,{complete:true,naturalWidth:1,naturalHeight:1,currentSrc:'data:x'});
          const accepted=c.setImageSourcePixels(img,1,1,raw),old=ctx.createPattern(img,'repeat');raw[0]=1;
          h.setState(img,{complete:false,currentSrc:'data:y'});
          h.setState(img,{complete:true,naturalWidth:1,naturalHeight:1,currentSrc:'data:y'});
          const next=ctx.createPattern(img,'repeat');ctx.fillStyle=next;ctx.fillRect(0,0,1,1);
          let missing=false;try{c.snapshotJSON(ctx)}catch(e){missing=e.name==='NotSupportedError'}
          const other=document.createElement('canvas').getContext('2d');other.fillStyle=old;other.fillRect(0,0,1,1);
          const rgba=JSON.parse(c.snapshotJSON(other))[0][2].__canvasPattern.rgba;
          const foreign=frame.contentDocument.createElement('canvas').getContext('2d');
          frame.contentDocument.adoptNode(img);const blocked=c.setImageSourcePixels(img,1,1,raw)===false;
          foreign.fillStyle=foreign.createPattern(img,'repeat');foreign.fillRect(0,0,1,1);
          return [denied,accepted,missing,rgba,blocked,c.setImageSourcePixels({},1,1,raw)===false];
        })()"#,
        );
        assert_eq!(actual, r#"[true,true,true,[9,8,7,255],true,true]"#);
    });
}

fn install_png_task_driver(scope: &mut v8::PinScope) {
    eval(scope, "globalThis.__pngTasks=[];globalThis.setTimeout=f=>{__pngTasks.push(f);return __pngTasks.length};globalThis.__pngStep=()=>{if(!__pngTasks.length)return false;__pngTasks.shift()();return true}");
    capture_popover_scheduler(scope);
}

fn run_png_async(scope: &mut v8::PinScope, source: &str) -> serde_json::Value {
    eval(scope, &format!("globalThis.__pngResult=null;({source}).then(v=>__pngResult=v,e=>__pngResult=String(e))"));
    for _ in 0..2048 {
        scope.perform_microtask_checkpoint();
        if !eval(scope, "__pngResult===null").is_true() {
            break;
        }
        assert!(
            eval(scope, "__pngStep()").is_true(),
            "PNG probe waits on no task"
        );
    }
    let actual = eval(scope, "__pngResult").to_rust_string_lossy(scope);
    serde_json::from_str(&actual).expect(&actual)
}

#[test]
fn data_png_loads_real_pixels_and_matches_chrome158_timing() {
    with_page("<!doctype html><body></body>", |scope| {
        let document = object(scope, "document");
        let record = get_interface_record(scope, document)
            .unwrap()
            .to_object(scope)
            .unwrap();
        let key = v8::String::new(scope, "canvasHost").unwrap();
        let host = record.get(scope, key.into()).unwrap();
        let key = v8::String::new(scope, "__canvasPngTest").unwrap();
        scope
            .get_current_context()
            .global(scope)
            .set(scope, key.into(), host);
        install_png_task_driver(scope);
        let actual = run_png_async(scope, include_str!("image_png_probe.js"));
        let control: serde_json::Value =
            serde_json::from_str(include_str!("image_png_chrome158.json")).unwrap();
        use sha2::Digest;
        assert_eq!(control["browser"], "158.0.8127.88");
        assert_eq!(
            control["probeSha256"],
            format!(
                "{:x}",
                sha2::Sha256::digest(include_str!("image_png_probe.js").as_bytes())
            )
        );
        assert_eq!(actual, control["result"]);
    });
}

#[test]
fn data_png_partial_alpha_patterns_match_dense_chrome158_control() {
    with_page("<!doctype html><body></body>", |scope| {
        let document = object(scope, "document");
        let record = get_interface_record(scope, document)
            .unwrap()
            .to_object(scope)
            .unwrap();
        let key = v8::String::new(scope, "canvasHost").unwrap();
        let host = record.get(scope, key.into()).unwrap();
        let key = v8::String::new(scope, "__canvasPngTest").unwrap();
        scope
            .get_current_context()
            .global(scope)
            .set(scope, key.into(), host);
        install_png_task_driver(scope);
        let actual = run_png_async(scope, include_str!("image_png_alpha_probe.js"));
        let control: serde_json::Value =
            serde_json::from_str(include_str!("image_png_alpha_chrome158.json")).unwrap();
        assert_eq!(actual.as_array().unwrap().len(), 513);
        for (index, row) in actual.as_array().unwrap().iter().take(512).enumerate() {
            let rgba =
                turbo_dom_raster::canvas_ops_rgba(256, 1, row[2]["snapshot"].as_str().unwrap())
                    .unwrap();
            let hash = rgba.iter().fold(2166136261u32, |hash, byte| {
                (hash ^ u32::from(*byte)).wrapping_mul(16777619)
            });
            assert_eq!(row[0], control["result"][index][0]);
            assert_eq!(row[1], control["result"][index][1]);
            assert_eq!(
                serde_json::json!(hash),
                control["result"][index][2],
                "alpha {} source {}",
                row[0],
                row[1]
            );
        }
        assert!(turbo_dom_raster::canvas_ops_rgba(
            64,
            64,
            actual[512][2]["snapshot"].as_str().unwrap()
        )
        .unwrap_err()
        .contains("readback half tie"));
        use sha2::Digest;
        assert_eq!(control["browser"], "158.0.8127.88");
        assert_eq!(
            control["probeSha256"],
            format!(
                "{:x}",
                sha2::Sha256::digest(include_str!("image_png_alpha_probe.js").as_bytes())
            )
        );
    });
}

#[test]
fn data_png_gray_sources_match_dense_chrome158_control() {
    with_page("<!doctype html><body></body>", |scope| {
        let document = object(scope, "document");
        let record = get_interface_record(scope, document)
            .unwrap()
            .to_object(scope)
            .unwrap();
        let key = v8::String::new(scope, "canvasHost").unwrap();
        let host = record.get(scope, key.into()).unwrap();
        let key = v8::String::new(scope, "__canvasPngTest").unwrap();
        scope
            .get_current_context()
            .global(scope)
            .set(scope, key.into(), host);
        install_png_task_driver(scope);
        let actual = run_png_async(scope, include_str!("image_png_gray_probe.js"));
        let control: serde_json::Value =
            serde_json::from_str(include_str!("image_png_gray_chrome158.json")).unwrap();
        assert_eq!(actual.as_array().unwrap().len(), 529);
        for (index, row) in actual.as_array().unwrap().iter().take(528).enumerate() {
            let rgba =
                turbo_dom_raster::canvas_ops_rgba(256, 1, row[2]["snapshot"].as_str().unwrap())
                    .unwrap();
            let hash = rgba.iter().fold(2166136261u32, |hash, byte| {
                (hash ^ u32::from(*byte)).wrapping_mul(16777619)
            });
            assert_eq!(row[0], control["result"][index][0]);
            assert_eq!(row[1], control["result"][index][1]);
            assert_eq!(
                serde_json::json!(hash),
                control["result"][index][2],
                "alpha {} source {}",
                row[0],
                row[1]
            );
        }
        assert!(turbo_dom_raster::canvas_ops_rgba(
            64,
            64,
            actual[528][2]["snapshot"].as_str().unwrap()
        )
        .unwrap_err()
        .contains("readback half tie"));
        use sha2::Digest;
        assert_eq!(control["browser"], "158.0.8127.88");
        assert_eq!(
            control["probeSha256"],
            format!(
                "{:x}",
                sha2::Sha256::digest(include_str!("image_png_gray_probe.js").as_bytes())
            )
        );
    });
}

#[test]
fn data_png_16_bit_gray_paths_match_chrome_and_rgb_stays_explicit() {
    with_page("<!doctype html><body></body>", |scope| {
        let document = object(scope, "document");
        let record = get_interface_record(scope, document)
            .unwrap()
            .to_object(scope)
            .unwrap();
        let key = v8::String::new(scope, "canvasHost").unwrap();
        let host = record.get(scope, key.into()).unwrap();
        let key = v8::String::new(scope, "__canvasPngTest").unwrap();
        scope
            .get_current_context()
            .global(scope)
            .set(scope, key.into(), host);
        install_png_task_driver(scope);
        let actual = run_png_async(scope, include_str!("image_png_16_probe.js"));
        let control: serde_json::Value =
            serde_json::from_str(include_str!("image_png_16_chrome158.json")).unwrap();
        assert_eq!(actual.as_array().unwrap().len(), 24);
        assert_ne!(control["result"][2][2], control["result"][3][2]);
        for (index, row) in actual.as_array().unwrap().iter().enumerate() {
            assert_eq!(row[0], control["result"][index][0]);
            assert_eq!(row[1], control["result"][index][1]);
            let label = row[0].as_str().unwrap();
            if label.starts_with("2-") || label.starts_with("6-") {
                assert_eq!(row[2], "NotSupportedError");
                continue;
            }
            let rgba =
                turbo_dom_raster::canvas_ops_rgba(256, 256, row[2]["snapshot"].as_str().unwrap())
                    .unwrap();
            let hash = rgba.iter().fold(2166136261u32, |hash, byte| {
                (hash ^ u32::from(*byte)).wrapping_mul(16777619)
            });
            assert_eq!(
                serde_json::json!(hash),
                control["result"][index][2],
                "alpha {} source {}",
                row[0],
                row[1]
            );
        }
        use sha2::Digest;
        assert_eq!(control["browser"], "158.0.8127.88");
        assert_eq!(
            control["probeSha256"],
            format!(
                "{:x}",
                sha2::Sha256::digest(include_str!("image_png_16_probe.js").as_bytes())
            )
        );
    });
}

#[test]
fn data_png_palette_and_low_bit_sources_match_chrome158_control() {
    with_page("<!doctype html><body></body>", |scope| {
        let document = object(scope, "document");
        let record = get_interface_record(scope, document)
            .unwrap()
            .to_object(scope)
            .unwrap();
        let key = v8::String::new(scope, "canvasHost").unwrap();
        let host = record.get(scope, key.into()).unwrap();
        let key = v8::String::new(scope, "__canvasPngTest").unwrap();
        scope
            .get_current_context()
            .global(scope)
            .set(scope, key.into(), host);
        install_png_task_driver(scope);
        let actual = run_png_async(scope, include_str!("image_png_palette_probe.js"));
        let control: serde_json::Value =
            serde_json::from_str(include_str!("image_png_palette_chrome158.json")).unwrap();
        assert_eq!(actual.as_array().unwrap().len(), 585);
        for (index, row) in actual.as_array().unwrap().iter().take(584).enumerate() {
            let rgba = turbo_dom_raster::canvas_ops_rgba(
                row[2]["width"].as_u64().unwrap() as u32,
                row[2]["height"].as_u64().unwrap() as u32,
                row[2]["snapshot"].as_str().unwrap(),
            )
            .unwrap();
            let hash = rgba.iter().fold(2166136261u32, |hash, byte| {
                (hash ^ u32::from(*byte)).wrapping_mul(16777619)
            });
            assert_eq!(row[0], control["result"][index][0]);
            assert_eq!(row[1], control["result"][index][1]);
            assert_eq!(
                serde_json::json!(hash),
                control["result"][index][2],
                "alpha {} source {}",
                row[0],
                row[1]
            );
        }
        assert!(turbo_dom_raster::canvas_ops_rgba(
            64,
            64,
            actual[584][2]["snapshot"].as_str().unwrap()
        )
        .unwrap_err()
        .contains("readback half tie"));
        use sha2::Digest;
        assert_eq!(control["browser"], "158.0.8127.88");
        assert_eq!(
            control["probeSha256"],
            format!(
                "{:x}",
                sha2::Sha256::digest(include_str!("image_png_palette_probe.js").as_bytes())
            )
        );
    });
}

#[test]
fn data_png_rgb_transparency_keys_match_chrome158_control() {
    with_page("<!doctype html><body></body>", |scope| {
        let document = object(scope, "document");
        let record = get_interface_record(scope, document)
            .unwrap()
            .to_object(scope)
            .unwrap();
        let key = v8::String::new(scope, "canvasHost").unwrap();
        let host = record.get(scope, key.into()).unwrap();
        let key = v8::String::new(scope, "__canvasPngTest").unwrap();
        scope
            .get_current_context()
            .global(scope)
            .set(scope, key.into(), host);
        install_png_task_driver(scope);
        let actual = run_png_async(scope, include_str!("image_png_rgb_key_probe.js"));
        let control: serde_json::Value =
            serde_json::from_str(include_str!("image_png_rgb_key_chrome158.json")).unwrap();
        assert_eq!(actual.as_array().unwrap().len(), 1036);
        for (index, row) in actual.as_array().unwrap().iter().enumerate() {
            let rgba = turbo_dom_raster::canvas_ops_rgba(
                row[2]["width"].as_u64().unwrap() as u32,
                row[2]["height"].as_u64().unwrap() as u32,
                row[2]["snapshot"].as_str().unwrap(),
            )
            .unwrap();
            let hash = rgba.iter().fold(2166136261u32, |hash, byte| {
                (hash ^ u32::from(*byte)).wrapping_mul(16777619)
            });
            assert_eq!(row[0], control["result"][index][0]);
            assert_eq!(row[1], control["result"][index][1]);
            assert_eq!(
                serde_json::json!(hash),
                control["result"][index][2],
                "alpha {} source {}",
                row[0],
                row[1]
            );
        }
        use sha2::Digest;
        assert_eq!(control["browser"], "158.0.8127.88");
        assert_eq!(
            control["probeSha256"],
            format!(
                "{:x}",
                sha2::Sha256::digest(include_str!("image_png_rgb_key_probe.js").as_bytes())
            )
        );
    });
}

#[test]
fn data_png_adam7_sources_match_chrome158_pass_boundary_controls() {
    with_page("<!doctype html><body></body>", |scope| {
        let document = object(scope, "document");
        let record = get_interface_record(scope, document)
            .unwrap()
            .to_object(scope)
            .unwrap();
        let key = v8::String::new(scope, "canvasHost").unwrap();
        let host = record.get(scope, key.into()).unwrap();
        let key = v8::String::new(scope, "__canvasPngTest").unwrap();
        scope
            .get_current_context()
            .global(scope)
            .set(scope, key.into(), host);
        install_png_task_driver(scope);
        let actual = run_png_async(scope, include_str!("image_png_interlace_probe.js"));
        let control: serde_json::Value =
            serde_json::from_str(include_str!("image_png_interlace_chrome158.json")).unwrap();
        assert_eq!(actual.as_array().unwrap().len(), 313);
        for (index, row) in actual.as_array().unwrap().iter().take(312).enumerate() {
            let rgba = turbo_dom_raster::canvas_ops_rgba(
                row[2]["width"].as_u64().unwrap() as u32,
                row[2]["height"].as_u64().unwrap() as u32,
                row[2]["snapshot"].as_str().unwrap(),
            )
            .unwrap();
            let hash = rgba.iter().fold(2166136261u32, |hash, byte| {
                (hash ^ u32::from(*byte)).wrapping_mul(16777619)
            });
            assert_eq!(row[0], control["result"][index][0]);
            assert_eq!(row[1], control["result"][index][1]);
            assert_eq!(
                serde_json::json!(hash),
                control["result"][index][2],
                "alpha {} source {}",
                row[0],
                row[1]
            );
        }
        // Chrome accepts partial pass data; the strict decoder publishes no partial pixels.
        assert_eq!(control["result"][312][2], "ready");
        assert_eq!(actual[312][2], "EncodingError");
        use sha2::Digest;
        assert_eq!(control["browser"], "158.0.8127.88");
        assert_eq!(
            control["probeSha256"],
            format!(
                "{:x}",
                sha2::Sha256::digest(include_str!("image_png_interlace_probe.js").as_bytes())
            )
        );
    });
}

#[test]
fn data_png_requests_keep_origin_tokens_and_host_override() {
    with_page("<!doctype html><body></body>", |scope| {
        eval(scope,"globalThis.__pngFrame=document.createElement('iframe');document.body.append(__pngFrame)");
        let global = scope.get_current_context().global(scope);
        for (expr, name, alias) in [
            ("document", "canvasHost", "__canvasPngTest"),
            (
                "__pngFrame.contentDocument",
                "canvasHost",
                "__foreignCanvasPngTest",
            ),
            ("document", "imageHost", "__imagePngTest"),
        ] {
            let document = object(scope, expr);
            let record = get_interface_record(scope, document)
                .unwrap()
                .to_object(scope)
                .unwrap();
            let key = v8::String::new(scope, name).unwrap();
            let value = record.get(scope, key.into()).unwrap();
            let key = v8::String::new(scope, alias).unwrap();
            global.set(scope, key.into(), value);
        }
        install_png_task_driver(scope);
        let actual = run_png_async(
            scope,
            r#"(async()=>{
          const url="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAIAAAB7QOjdAAAAD0lEQVR4nGP4z8DA4PsfAAeaAkwMuAuvAAAAAElFTkSuQmCC";
          __canvasPngTest.setDocumentOrigin('https://png-a.test');__foreignCanvasPngTest.setDocumentOrigin('https://png-b.test');
          const image=new Image();image.src=url;await image.decode();
          const ctx=document.createElement('canvas').getContext('2d'),saved=ctx.createPattern(image,'repeat');
          __pngFrame.contentDocument.adoptNode(image);
          const foreign=__pngFrame.contentDocument.createElement('canvas').getContext('2d');
          const pending=foreign.createPattern(image,'repeat')===null;await image.decode();
          const next=foreign.createPattern(image,'repeat');foreign.fillStyle=next;foreign.fillRect(0,0,2,1);
          const moved=JSON.parse(__foreignCanvasPngTest.snapshotJSON(foreign))[0][2].__canvasPattern.rgba;
          ctx.fillStyle=saved;ctx.fillRect(0,0,2,1);
          const old=JSON.parse(__canvasPngTest.snapshotJSON(ctx))[0][2].__canvasPattern.rgba;
          const blockedCtx=document.createElement('canvas').getContext('2d');blockedCtx.fillStyle=next;blockedCtx.fillRect(0,0,2,1);
          let blocked=false;try{__canvasPngTest.snapshotJSON(blockedCtx)}catch(e){blocked=e.name==='NotSupportedError'}
          const host=new Image();host.src=url;
          __imagePngTest.setState(host,{complete:true,naturalWidth:1,naturalHeight:1,currentSrc:'host:override'});
          __canvasPngTest.setImageSourcePixels(host,1,1,new Uint8Array([99,98,97,255]));
          await Promise.resolve();
          const hostCtx=document.createElement('canvas').getContext('2d');hostCtx.fillStyle=hostCtx.createPattern(host,'repeat');hostCtx.fillRect(0,0,1,1);
          const override=JSON.parse(__canvasPngTest.snapshotJSON(hostCtx))[0][2].__canvasPattern.rgba;
          const unknown=new Image();unknown.src=url;await unknown.decode();unknown.setAttribute('srcset','https://missing.test/image.png 1x');
          const unavailable=ctx.createPattern(unknown,'repeat')===null;
          return JSON.stringify([pending,moved,old,blocked,host.currentSrc,override,unavailable]);
        })()"#,
        );
        assert_eq!(
            actual,
            serde_json::json!([
                true,
                [255, 0, 0, 255, 0, 77, 255, 255],
                [255, 0, 0, 255, 0, 77, 255, 255],
                true,
                "host:override",
                [99, 98, 97, 255],
                true
            ])
        );
    });
}

#[test]
fn data_png_16_bit_unproved_alpha_and_keys_publish_no_pixels() {
    with_page("<!doctype html><body></body>", |scope| {
        install_png_task_driver(scope);
        let actual = run_png_async(
            scope,
            r#"(async()=>{
          const result=[];
          for(const url of ["data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABEAQAAADljNBBAAAADUlEQVR4nGMQMmlgAAAB6QDHehebJwAAAABJRU5ErkJggg==", "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABEAAAAABq7kcWAAAAAnRSTlMBAG+I/HkAAAALSURBVHicY2BkAAAABQAC0WYzeAAAAABJRU5ErkJggg=="]){const image=new Image();image.src=url;const error=await image.decode().then(()=>'resolved',e=>e.name);let bitmap;try{await createImageBitmap(image);bitmap='ready'}catch(e){bitmap=e.name}result.push([error,image.naturalWidth,bitmap]);}
          return JSON.stringify(result);
        })()"#,
        );
        assert_eq!(
            actual,
            serde_json::json!([
                ["NotSupportedError", 0, "NotSupportedError"],
                ["NotSupportedError", 0, "NotSupportedError"]
            ])
        );
    });
}

#[test]
fn data_png_parser_insertions_match_chrome158_without_source_reads() {
    with_page("<!doctype html><body></body>", |scope| {
        let document = object(scope, "document");
        let record = get_interface_record(scope, document)
            .unwrap()
            .to_object(scope)
            .unwrap();
        let key = v8::String::new(scope, "canvasHost").unwrap();
        let host = record.get(scope, key.into()).unwrap();
        let key = v8::String::new(scope, "__canvasPngTest").unwrap();
        scope
            .get_current_context()
            .global(scope)
            .set(scope, key.into(), host);
        install_png_task_driver(scope);
        let mut actual = run_png_async(scope, include_str!("image_png_insertion_probe.js"));
        let control: serde_json::Value =
            serde_json::from_str(include_str!("image_png_insertion_chrome158.json")).unwrap();
        for row in actual.as_array_mut().unwrap() {
            let value = row.as_array_mut().unwrap().last_mut().unwrap();
            if let Some(snapshot) = value.get("snapshot").and_then(|v| v.as_str()) {
                *value =
                    serde_json::json!(turbo_dom_raster::canvas_ops_rgba(2, 1, snapshot).unwrap());
            }
        }
        assert_eq!(actual, control["result"]);
        use sha2::Digest;
        assert_eq!(
            control["probeSha256"],
            format!(
                "{:x}",
                sha2::Sha256::digest(include_str!("image_png_insertion_probe.js").as_bytes())
            )
        );
    });
}

#[test]
fn data_png_insertion_discovery_survives_consumer_adoption_and_page_poisoning() {
    with_page(
        "<!doctype html><body><div id=holder></div></body>",
        |scope| {
            install_png_task_driver(scope);
            let document = object(scope, "document");
            let record = get_interface_record(scope, document)
                .unwrap()
                .to_object(scope)
                .unwrap();
            let key = v8::String::new(scope, "canvasHost").unwrap();
            let host = record.get(scope, key.into()).unwrap();
            let key = v8::String::new(scope, "__canvasPngTest").unwrap();
            scope
                .get_current_context()
                .global(scope)
                .set(scope, key.into(), host);
            let callback=eval(scope,r#"(()=>{
          globalThis.__pngInert=document.implementation.createHTMLDocument('idle');globalThis.__pngMoved=null;
          const holder=document.getElementById('holder');let once=false;
          return event=>{if(!once&&event.type==='childList'&&event.target===holder&&event.addedNodes.length){once=true;__pngMoved=event.addedNodes[0];__pngInert.body.append(__pngMoved);}};
        })()"#).to_object(scope).unwrap();
            let callback = v8::Local::<v8::Function>::try_from(callback).unwrap();
            assert!(install_mutation_consumer(scope, document, callback));
            eval(
                scope,
                r#"Document.prototype.querySelectorAll=function(){throw Error('guest query')};Element.prototype.querySelectorAll=function(){throw Error('guest query')};globalThis.Event=function(){throw Error('guest Event')};globalThis.setTimeout=function(){throw Error('guest timer')};document.getElementById('holder').innerHTML='<img src="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAIAAAB7QOjdAAAAD0lEQVR4nGP4z8DA4PsfAAeaAkwMuAuvAAAAAElFTkSuQmCC">';globalThis.__pngLoads=[];__pngMoved.onload=e=>__pngLoads.push(e.isTrusted)"#,
            );
            scope.perform_microtask_checkpoint();
            assert_eq!(json(scope,"[__pngMoved.ownerDocument===__pngInert,__pngMoved.complete,__pngMoved.naturalWidth,__pngMoved.currentSrc,__pngLoads,__pngTasks.length]"),"[true,true,0,\"\",[],0]");
            let actual = run_png_async(
                scope,
                r#"(async()=>{
          document.body.append(__pngMoved);await Promise.resolve();const micro=[__pngMoved.complete,__pngMoved.naturalWidth];await __pngMoved.decode();
          const ctx=document.createElement('canvas').getContext('2d');ctx.fillStyle=ctx.createPattern(__pngMoved,'repeat');ctx.fillRect(0,0,2,1);
          return JSON.stringify([micro,__pngLoads,JSON.parse(__canvasPngTest.snapshotJSON(ctx))[0][2].__canvasPattern.rgba]);
        })()"#,
            );
            assert_eq!(
                actual,
                serde_json::json!([[true, 2], [true], [255, 0, 0, 255, 0, 77, 255, 255]])
            );
            remove_mutation_consumer(scope, document);
        },
    );
}

#[test]
fn data_png_limits_and_missing_task_driver_fail_without_pixels() {
    with_page("<!doctype html><body></body>", |scope| {
        install_png_task_driver(scope);
        let actual = run_png_async(
            scope,
            r#"(async()=>{
          const cases=[["short-palette", "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAMAAAAoyzS7AAAABlBMVEX/AAAA/wDSh+9xAAAACklEQVR4nGNgBAAAAwACS/Xd6gAAAABJRU5ErkJggg==", "NotSupportedError"], ["profile", "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAABGdBTUEAALGPC/xhBQAAAA1JREFUeJxjYGRi/g8AARQBBta5pkUAAAAASUVORK5CYII=", "NotSupportedError"], ["size", "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAQAAEAAAABCAYAAAATDSl1AAAADUlEQVR4nGNgZGL+DwABFAEG1rmmRQAAAABJRU5ErkJggg==", "NotSupportedError"], ["crc", "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGNgZGL+DwABFAEG1rmmRQAAAABJRU5ErkJggw==", "EncodingError"]],result=[];
          for(const [name,url] of cases){
            const image=new Image(),events=[];image.onerror=e=>events.push(e.isTrusted);image.src=url;
            const error=await image.decode().then(()=>'resolved',e=>e.name);
            let draw='ready';try{document.createElement('canvas').getContext('2d').createPattern(image,'repeat')}catch(e){draw=e.name}
            result.push([name,error,events,image.naturalWidth,draw]);
          }
          return JSON.stringify(result);
        })()"#,
        );
        assert_eq!(
            actual,
            serde_json::json!([
                [
                    "short-palette",
                    "NotSupportedError",
                    [true],
                    0,
                    "InvalidStateError"
                ],
                [
                    "profile",
                    "NotSupportedError",
                    [true],
                    0,
                    "InvalidStateError"
                ],
                ["size", "NotSupportedError", [true], 0, "InvalidStateError"],
                ["crc", "EncodingError", [true], 0, "InvalidStateError"]
            ])
        );
    });
    with_page("<!doctype html><body></body>", |scope| {
        eval(
            scope,
            r#"globalThis.__pngResult=null;const image=new Image();image.src="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAIAAAB7QOjdAAAAD0lEQVR4nGP4z8DA4PsfAAeaAkwMuAuvAAAAAElFTkSuQmCC";image.decode().then(()=>__pngResult='resolved',e=>__pngResult=e.name)"#,
        );
        scope.perform_microtask_checkpoint();
        assert_eq!(
            eval(scope, "__pngResult").to_rust_string_lossy(scope),
            "NotSupportedError"
        );
        assert_eq!(
            json(scope, "[image.complete,image.naturalWidth]"),
            "[true,0]"
        );
        install_png_task_driver(scope);
        assert_eq!(run_png_async(scope,"(async()=>{image.src=image.getAttribute('src');await image.decode();return JSON.stringify([image.complete,image.naturalWidth])})()"),serde_json::json!([true,2]));
    });
}

#[test]
fn data_png_parsed_sources_and_private_load_hooks_ignore_page_poisoning() {
    with_page("<!doctype html><body><img id=png src='data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAIAAAB7QOjdAAAAD0lEQVR4nGP4z8DA4PsfAAeaAkwMuAuvAAAAAElFTkSuQmCC'></body>", |scope| {
        install_png_task_driver(scope);
        let document = object(scope,"document");
        let record = get_interface_record(scope,document).unwrap().to_object(scope).unwrap();
        let key = v8::String::new(scope,"canvasHost").unwrap();let host=record.get(scope,key.into()).unwrap();
        let key=v8::String::new(scope,"__canvasPngTest").unwrap();scope.get_current_context().global(scope).set(scope,key.into(),host);
        eval(scope,"globalThis.png=document.getElementById('png');globalThis.__pngEvents=[];png.onload=e=>__pngEvents.push(e.isTrusted);globalThis.Event=function(){throw Error('guest Event')};globalThis.setTimeout=function(){throw Error('guest timer')};Object.defineProperty(Object.prototype,'imagePngRequest',{set(){throw Error('guest record')},configurable:true})");
        scope.perform_microtask_checkpoint();
        assert_eq!(json(scope,"[png.complete,png.naturalWidth,png.naturalHeight]"),"[true,2,1]");
        assert!(eval(scope,"__pngStep()").is_true());
        assert_eq!(json(scope,"__pngEvents"),"[true]");
        let actual=run_png_async(scope,r#"(async()=>{
          const image=new Image();Object.defineProperty(image,'src',{get(){throw Error('guest src')}});
          Element.prototype.setAttribute.call(image,'src',"data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAIAAAB7QOjdAAAAD0lEQVR4nGP4z8DA4PsfAAeaAkwMuAuvAAAAAElFTkSuQmCC");await image.decode();
          Object.defineProperty(image,'naturalWidth',{value:999});
          const ctx=document.createElement('canvas').getContext('2d');ctx.fillStyle=ctx.createPattern(image,'repeat');ctx.fillRect(0,0,2,1);
          const source=JSON.parse(__canvasPngTest.snapshotJSON(ctx))[0][2].__canvasPattern;
          return JSON.stringify([source.width,source.height,source.rgba]);
        })()"#);
        assert_eq!(actual,serde_json::json!([2,1,[255,0,0,255,0,77,255,255]]));
    });
}

#[test]
fn image_source_mutation_matches_chrome158_and_cancels_stale_pixels() {
    with_page("<!doctype html><body></body>", |scope| {
        let document = object(scope, "document");
        let record = get_interface_record(scope, document)
            .unwrap()
            .to_object(scope)
            .unwrap();
        let global = scope.get_current_context().global(scope);
        for (name, alias) in [
            ("canvasHost", "__canvasImageTest"),
            ("imageHost", "__imageStateTest"),
        ] {
            let key = v8::String::new(scope, name).unwrap();
            let value = record.get(scope, key.into()).unwrap();
            let key = v8::String::new(scope, alias).unwrap();
            global.set(scope, key.into(), value);
        }
        let probe = include_str!("image_source_lifecycle_probe.js");
        eval(scope, &format!("globalThis.__sourceResult=null;({probe}).then(v=>__sourceResult=v,e=>__sourceResult=String(e))"));
        scope.perform_microtask_checkpoint();
        let actual = eval(scope, "__sourceResult").to_rust_string_lossy(scope);
        let control: serde_json::Value =
            serde_json::from_str(include_str!("image_source_lifecycle_chrome158.json")).unwrap();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&actual).unwrap(),
            control["result"]
        );
        let actual = json(
            scope,
            r#"(() => {
          const i=new Image(),c=__canvasImageTest,h=__imageStateTest,ctx=document.createElement('canvas').getContext('2d');
          i.src='data:x';h.setState(i,{complete:true,naturalWidth:1,naturalHeight:1,currentSrc:'data:x'});
          c.setImageSourcePixels(i,1,1,new Uint8Array([9,8,7,255]));const saved=ctx.createPattern(i,'repeat');
          i.src='data:y';const denied=c.setImageSourcePixels(i,1,1,new Uint8Array([1,2,3,255]))===false;
          ctx.fillStyle=saved;ctx.fillRect(0,0,1,1);
          const rgba=JSON.parse(c.snapshotJSON(ctx))[0][2].__canvasPattern.rgba;
          globalThis.__decodeResult='pending';i.decode().then(()=>__decodeResult='resolved',e=>__decodeResult=e.name);
          i.setAttribute('src','data:z');
          h.setState(i,{complete:true,naturalWidth:1,naturalHeight:1,currentSrc:'data:z'});
          const unknown=ctx.createPattern(i,'repeat');ctx.fillStyle=unknown;ctx.fillRect(0,0,1,1);
          let missing=false;try{c.snapshotJSON(ctx)}catch(e){missing=e.name==='NotSupportedError'}
          return [denied,rgba,missing];
        })()"#,
        );
        assert_eq!(actual, r#"[true,[9,8,7,255],true]"#);
        scope.perform_microtask_checkpoint();
        assert_eq!(
            eval(scope, "__decodeResult").to_rust_string_lossy(scope),
            "EncodingError"
        );
        assert_eq!(
            json(
                scope,
                r#"(() => {
          const f=document.createElement('iframe');document.body.append(f);
          const image=f.contentDocument.createElement('img');image.src='data:one';
          __imageStateTest.setState(image,{complete:true,naturalWidth:3,naturalHeight:2,currentSrc:'data:one'});
          Object.defineProperty(image,'src',{get(){throw Error('guest src')},set(){throw Error('guest src')}});
          Element.prototype.setAttribute.call(image,'src','data:two');
          const before=[image.complete,image.naturalWidth,image.currentSrc];
          document.adoptNode(image);
          __imageStateTest.setState(image,{complete:true,naturalWidth:3,naturalHeight:2,currentSrc:'data:two'});
          Element.prototype.setAttribute.call(image,'src','data:three');
          return [before,[image.complete,image.naturalWidth,image.currentSrc]];
        })()"#
            ),
            r#"[[false,3,"data:one"],[false,3,"data:two"]]"#
        );
    });
}

#[test]
fn canvas_pattern_without_video_frames_is_transparent() {
    let answer = canvas_host_probe(
        r#"(() => {
      const c=document.createElement('canvas').getContext('2d'),v=document.createElement('video');
      c.fillStyle=c.createPattern(v,'repeat');c.fillRect(0,0,1,1);
      return JSON.parse(__canvasRestoreHost.snapshotJSON(c))[0][2].__canvasPattern.rgba;
    })()"#,
    );
    assert_eq!(answer, "[0,0,0,0]");
}

#[test]
fn canvas_pattern_pixels_do_not_follow_adopted_image_to_another_document() {
    with_page("<!doctype html><body></body>", |scope| {
        eval(scope, "globalThis.ownerFrame=document.createElement('iframe');document.body.append(ownerFrame)");
        let global = scope.get_current_context().global(scope);
        for (expr, name, alias) in [
            ("document", "imageHost", "__adoptImage"),
            ("document", "canvasHost", "__adoptCanvas"),
            (
                "ownerFrame.contentDocument",
                "canvasHost",
                "__foreignCanvas",
            ),
        ] {
            let doc = object(scope, expr);
            let record = get_interface_record(scope, doc)
                .unwrap()
                .to_object(scope)
                .unwrap();
            let key = v8::String::new(scope, name).unwrap();
            let value = record.get(scope, key.into()).unwrap();
            let key = v8::String::new(scope, alias).unwrap();
            global.set(scope, key.into(), value);
        }
        let actual = json(
            scope,
            r#"(() => {
          const img=document.createElement('img');__adoptImage.setState(img,{complete:true,naturalWidth:1,naturalHeight:1,currentSrc:'data:x'});
          __adoptCanvas.setImageSourcePixels(img,1,1,new Uint8Array([9,8,7,255]));
          const foreignDoc=ownerFrame.contentDocument,ctx=foreignDoc.createElement('canvas').getContext('2d');
          const check=()=>{ctx.fillStyle=ctx.createPattern(img,'repeat');ctx.fillRect(0,0,1,1);try{__foreignCanvas.snapshotJSON(ctx);return false}catch(e){return e.name==='NotSupportedError'}};
          const before=check();
          const original=document.createElement('canvas').getContext('2d'),shared=original.createPattern(img,'repeat');
          const other=foreignDoc.createElement('canvas').getContext('2d');other.fillStyle=shared;other.fillRect(0,0,1,1);
          let sharingBlocked=false;try{const ops=JSON.parse(__foreignCanvas.snapshotJSON(other));sharingBlocked=!(ops[0][2]&&ops[0][2].__canvasPattern)}catch(e){sharingBlocked=e.name==='NotSupportedError'}
          foreignDoc.adoptNode(img);const after=check();
          return [before,sharingBlocked,after,__adoptCanvas.setImageSourcePixels(img,1,1,new Uint8Array([1,2,3,255]))===false];
        })()"#,
        );
        assert_eq!(actual, "[true,true,true,true]");
    });
}

#[test]
fn canvas_pattern_checks_destination_document_at_draw_time() {
    let answer = canvas_host_probe(
        r#"(() => {
      const img=document.createElement('canvas');img.width=img.height=1;
      img.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray([1,2,3,255]),1,1),0,0);
      const target=document.createElement('canvas'),ctx=target.getContext('2d');
      const pat=ctx.createPattern(img,'repeat');ctx.fillStyle=pat;
      const frame=document.createElement('iframe');document.body.append(frame);
      frame.contentDocument.adoptNode(target);ctx.fillRect(0,0,1,1);
      document.adoptNode(target);
      try{__canvasRestoreHost.snapshotJSON(ctx);return false}catch(e){return e.name==='NotSupportedError'}
    })()"#,
    );
    assert_eq!(answer, "true");
}

#[test]
fn canvas_bitmap_source_snapshot_checks_brands_and_document() {
    let answer = canvas_host_probe(
        r#"(() => {
      const host=__canvasRestoreHost,frame=document.createElement('iframe');document.body.append(frame);
      const data=new frame.contentWindow.ImageData(new frame.contentWindow.Uint8ClampedArray([3,4,5,255]),1,1);
      const own=document.createElement('canvas'),other=frame.contentDocument.createElement('canvas');own.width=own.height=other.width=other.height=1;
      const first=host.snapshotImageSource(data);data.data[0]=100;
      const second=host.snapshotImageSource(own),denied=host.snapshotImageSource(other)===null;
      return [host.isImageSource(data),host.isImageSource(Object.create(ImageData.prototype)),first.rgba,second.rgba,denied];
    })()"#,
    );
    assert_eq!(answer, r#"[true,false,[3,4,5,255],[0,0,0,0],true]"#);
}

#[test]
fn canvas_raster_proof_accepts_only_private_opaque_integer_rects() {
    let answer = canvas_host_probe(
        r##"(() => {
      const host=__canvasRestoreHost,make=()=>{const c=document.createElement('canvas');c.width=c.height=2;return [c,c.getContext('2d')]};
      const [good,ctx]=make();ctx.fillStyle='#ff0000';ctx.fillRect(0,0,1,1);
      ctx._ops[0][1][0]=200;const safe=JSON.parse(host.rasterProofJSON(good));
      const bad=[];
      for(const mutate of [
        c=>{c.beginPath();c.rect(0,0,1,1);c.clip()},
        c=>{c.shadowColor='red';c.shadowBlur=1},
        c=>{c.filter='blur(1px)'},
        c=>{c.globalAlpha=.5},
        c=>{c.globalCompositeOperation='copy'},
        c=>{c.scale(2,2)},
        c=>{c.putImageData(new ImageData(1,1),0,0)},
        c=>{c.fillStyle='rgba(255,0,0,.5)'},
      ]){const [canvas,c]=make();mutate(c);c.fillRect(0,0,1,1);bad.push(host.rasterProofJSON(canvas)===null)}
      const [fraction,c]=make();c.fillRect(.5,0,1,1);bad.push(host.rasterProofJSON(fraction)===null);
      const [tampered,t]=make();t.fillStyle='red';Object.defineProperty(t,'fillStyle',{value:'blue',writable:true,configurable:true});t.fillRect(0,0,1,1);bad.push(host.rasterProofJSON(tampered)===null);
      const [alpha,a]=make();Object.defineProperty(a,'globalAlpha',{value:.5,writable:true,configurable:true});a.fillRect(0,0,1,1);bad.push(host.rasterProofJSON(alpha)===null);
      const [intrinsic,i]=make(),originalMap=Array.prototype.map;try{Array.prototype.map=function(...args){return originalMap.apply(this,args)};i.fillRect(0,0,1,1)}finally{Array.prototype.map=originalMap}bad.push(host.rasterProofJSON(intrinsic)===null);
      const [globalArray,q]=make(),NativeArray=globalThis.Array;try{globalThis.Array={prototype:{slice:{call:()=>({map:()=>[9,9,9,9]})}}};q.fillRect(0,0,1,1)}finally{globalThis.Array=NativeArray}bad.push(host.rasterProofJSON(globalArray)===null);
      const [sliceCall,sc]=make(),nativeSlice=Array.prototype.slice;try{nativeSlice.call=()=>({map:()=>[9,9,9,9]});sc.fillRect(0,0,1,1)}finally{delete nativeSlice.call}bad.push(host.rasterProofJSON(sliceCall)===null);
      const [poisoned,z]=make(),nativeSet=Object.setPrototypeOf,oldToJSON=Object.getOwnPropertyDescriptor(Array.prototype,'toJSON');let poisonSafe;
      try{Object.setPrototypeOf=()=>{};Array.prototype.toJSON=()=>[9,9,9,9];z.fillRect(0,0,1,1);poisonSafe=host.rasterProofJSON(poisoned)==='[["fillRect",[0,0,1,1],"#000000","#000000","10px sans-serif","alphabetic","start",1,"source-over"]]'}
      finally{Object.setPrototypeOf=nativeSet;if(oldToJSON)Object.defineProperty(Array.prototype,'toJSON',oldToJSON);else delete Array.prototype.toJSON}bad.push(poisonSafe);
      const [symbolCanvas,sym]=make(),NativeSymbol=globalThis.Symbol;try{globalThis.Symbol=null;sym.fillRect(0,0,1,1)}finally{globalThis.Symbol=NativeSymbol}bad.push(host.rasterProofJSON(symbolCanvas)!==null);
      const [hasCanvas,h]=make(),nativeHas=Object.hasOwn;let filterReads=0;Object.defineProperty(h,'filter',{get(){filterReads++;throw Error('guest')},configurable:true});try{Object.hasOwn=()=>true;h.fillRect(0,0,1,1)}finally{Object.hasOwn=nativeHas}bad.push(host.rasterProofJSON(hasCanvas)===null&&filterReads===0);
      const [polluted,p]=make();Object.defineProperty(p,'fillStyle',{value:'blue',writable:true,configurable:true});let leaked=0;const oldGet=Object.getOwnPropertyDescriptor(Object.prototype,'get');try{Object.defineProperty(Object.prototype,'get',{get(){leaked++;throw Error('guest')},configurable:true});p.fillRect(0,0,1,1)}finally{if(oldGet)Object.defineProperty(Object.prototype,'get',oldGet);else delete Object.prototype.get}bad.push(host.rasterProofJSON(polluted)===null&&leaked===0);
      const [borrowed,b]=make(),[,other]=make();other.fillRect.call(b,0,0,1,1);bad.push(host.rasterProofJSON(borrowed)===null);
      return [safe[0][1],safe[0][2],bad];
    })()"##,
    );
    assert_eq!(
        answer,
        r##"[[0,0,1,1],"#ff0000",[true,true,true,true,true,true,true,true,true,true,true,true,true,true,true,true,true,true,true]]"##
    );
}

#[test]
fn canvas_document_principals_do_not_follow_relaxed_security_tokens() {
    with_page("<!doctype html><body></body>", |scope| {
        eval(scope,"globalThis.originFrame=document.createElement('iframe');document.body.append(originFrame)");
        let global = scope.get_current_context().global(scope);
        let top = scope.get_current_context();
        let top_document = object(scope, "document");
        let top_record = get_interface_record(scope, top_document)
            .unwrap()
            .to_object(scope)
            .unwrap();
        for (name, alias) in [
            ("canvasHost", "__originTopCanvas"),
            ("imageHost", "__originTopImage"),
        ] {
            let key = v8::String::new(scope, name).unwrap();
            let value = top_record.get(scope, key.into()).unwrap();
            let key = v8::String::new(scope, alias).unwrap();
            global.set(scope, key.into(), value);
        }
        let child_document = object(scope, "originFrame.contentDocument");
        let child = child_document.get_creation_context(scope).unwrap();
        let child_record = get_interface_record(scope, child_document)
            .unwrap()
            .to_object(scope)
            .unwrap();
        let key = v8::String::new(scope, "canvasHost").unwrap();
        let child_host = child_record.get(scope, key.into()).unwrap();
        let key = v8::String::new(scope, "__originChildCanvas").unwrap();
        global.set(scope, key.into(), child_host);
        let origin_a = v8::String::new(scope, "https://a.example").unwrap();
        let origin_b = v8::String::new(scope, "https://b.example").unwrap();
        top.set_security_token(origin_a.into());
        child.set_security_token(origin_a.into());
        eval(
            scope,
            "__originTopCanvas.setDocumentOrigin('https://a.example')",
        );
        child.set_security_token(origin_b.into());
        {
            let scope = &mut v8::ContextScope::new(scope, child);
            let child_global = scope.get_current_context().global(scope);
            let key = v8::String::new(scope, "__originPrivateHost").unwrap();
            child_global.set(scope, key.into(), child_host);
            eval(
                scope,
                "__originPrivateHost.setDocumentOrigin('https://b.example')",
            );
        }
        // Simulate later document.domain relaxation: V8 tokens now match, but
        // the immutable tuple origins must continue to prevent pixel replay.
        child.set_security_token(origin_a.into());
        {
            let scope = &mut v8::ContextScope::new(scope, child);
            eval(
                scope,
                "__originPrivateHost.setDocumentOrigin('https://a.example')",
            );
        }
        let actual = json(
            scope,
            r#"(() => {
          const image=document.createElement('img');__originTopImage.setState(image,{complete:true,naturalWidth:1,naturalHeight:1,currentSrc:'data:x'});
          __originTopCanvas.setImageSourcePixels(image,1,1,new Uint8Array([9,8,7,255]));
          const target=originFrame.contentDocument.createElement('canvas'),ctx=target.getContext('2d');
          ctx.fillStyle=ctx.createPattern(image,'repeat');ctx.fillRect(0,0,1,1);
          try{__originChildCanvas.snapshotJSON(ctx);return false}catch(e){return e.name==='NotSupportedError'}
        })()"#,
        );
        assert_eq!(actual, "true");
    });
}

#[test]
fn canvas_opaque_documents_cannot_inherit_a_tuple_principal() {
    with_page("<!doctype html><body></body>", |scope| {
        eval(scope,"globalThis.originFrame=document.createElement('iframe');document.body.append(originFrame)");
        let global = scope.get_current_context().global(scope);
        let top = scope.get_current_context();
        let top_document = object(scope, "document");
        let top_record = get_interface_record(scope, top_document)
            .unwrap()
            .to_object(scope)
            .unwrap();
        for (name, alias) in [
            ("canvasHost", "__originTopCanvas"),
            ("imageHost", "__originTopImage"),
        ] {
            let key = v8::String::new(scope, name).unwrap();
            let value = top_record.get(scope, key.into()).unwrap();
            let key = v8::String::new(scope, alias).unwrap();
            global.set(scope, key.into(), value);
        }
        let child_document = object(scope, "originFrame.contentDocument");
        let child = child_document.get_creation_context(scope).unwrap();
        let child_record = get_interface_record(scope, child_document)
            .unwrap()
            .to_object(scope)
            .unwrap();
        let key = v8::String::new(scope, "canvasHost").unwrap();
        let child_host = child_record.get(scope, key.into()).unwrap();
        let key = v8::String::new(scope, "__originChildCanvas").unwrap();
        global.set(scope, key.into(), child_host);
        let origin_a = v8::String::new(scope, "https://a.example").unwrap();
        top.set_security_token(origin_a.into());
        child.set_security_token(origin_a.into());
        eval(
            scope,
            "__originTopCanvas.setDocumentOrigin('https://a.example')",
        );
        child.use_default_security_token();
        {
            let scope = &mut v8::ContextScope::new(scope, child);
            let child_global = scope.get_current_context().global(scope);
            let key = v8::String::new(scope, "__originPrivateHost").unwrap();
            child_global.set(scope, key.into(), child_host);
            eval(
                scope,
                "__originPrivateHost.setDocumentOrigin('https://a.example')",
            );
        }
        // Even a later matching V8 token and reseed cannot upgrade an opaque document.
        child.set_security_token(origin_a.into());
        {
            let scope = &mut v8::ContextScope::new(scope, child);
            eval(
                scope,
                "__originPrivateHost.setDocumentOrigin('https://a.example')",
            );
        }
        let actual = json(
            scope,
            r#"(() => {
          const image=document.createElement('img');__originTopImage.setState(image,{complete:true,naturalWidth:1,naturalHeight:1,currentSrc:'data:x'});
          __originTopCanvas.setImageSourcePixels(image,1,1,new Uint8Array([9,8,7,255]));
          const target=originFrame.contentDocument.createElement('canvas'),ctx=target.getContext('2d');
          ctx.fillStyle=ctx.createPattern(image,'repeat');ctx.fillRect(0,0,1,1);
          try{__originChildCanvas.snapshotJSON(ctx);return false}catch(e){return e.name==='NotSupportedError'}
        })()"#,
        );
        assert_eq!(actual, "true");
    });
}

#[test]
fn canvas_host_private_pixels_and_size_resist_array_prototype_poisoning() {
    let answer = canvas_host_probe(
        r#"(() => {
      const host=__canvasRestoreHost,canvas=document.createElement('canvas');canvas.width=2;canvas.height=1;
      canvas.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray([1,2,3,255]),1,1),0,0);
      const source={};host.setImageSourceState(source,'video-frame');const bytes=new Uint8Array([9,8,7,255]);
      const nativeSet=Object.setPrototypeOf,old=Object.getOwnPropertyDescriptor(Array.prototype,'0');let calls=0,size,canvasPixels,hostPixels;
      try{
        Object.setPrototypeOf=()=>{};Object.defineProperty(Array.prototype,'0',{set(){calls++;throw Error('guest')},configurable:true});
        size=host.size(canvas);canvasPixels=host.snapshotPatternSource(canvas);host.setImageSourcePixels(source,1,1,bytes);hostPixels=host.snapshotImageSource(source);
      }finally{Object.setPrototypeOf=nativeSet;if(old)Object.defineProperty(Array.prototype,'0',old);else delete Array.prototype[0]}
      return [calls,Object.getPrototypeOf(size)===null,size[0],size[1],Object.getPrototypeOf(canvasPixels.rgba)===null,canvasPixels.rgba[0],Object.getPrototypeOf(hostPixels.rgba)===null,hostPixels.rgba[0]];
    })()"#,
    );
    assert_eq!(answer, "[0,true,2,1,true,1,true,9]");
}

#[cfg(feature = "host-internals")]
#[test]
fn native_top_layer_membership_is_bounded_and_fail_closed() {
    use crate::host_internals as host;
    use sha2::Digest;
    let probe = include_str!("top_layer_order_probe.js");
    let control: serde_json::Value =
        serde_json::from_str(include_str!("top_layer_order_chrome158.json")).unwrap();
    assert_eq!(
        control["probeSha256"],
        format!("{:x}", sha2::Sha256::digest(probe.as_bytes()))
    );
    with_page(
        "<!doctype html><dialog id=d><div id=p popover=manual></div></dialog>",
        |scope| {
            let document = object(scope, "document");
            let dialog = object(scope, "document.querySelector('#d')");
            let popover = object(scope, "document.querySelector('#p')");
            let forged = object(scope, "new Proxy(document, {get(){throw Error('trap')}})");
            assert!(host::top_layer_membership(scope, forged, 100).is_none());
            assert!(host::top_layer_membership(scope, dialog, 100).is_none());
            let before = host::top_layer_membership(scope, document, 100).unwrap();
            assert!(before.modal_dialogs.is_empty());
            assert!(before.popovers.is_empty());
            assert!(
                !before.membership_complete
                    && before.cross_kind_order_available
                    && !before.paint_order_available
                    && !before.backdrop_evidence_available
            );
            eval(scope, "document.querySelector('#d').showModal();document.querySelector('#p').showPopover()");
            let dialog_id = host::handle_of(scope, dialog).unwrap();
            let popover_id = host::handle_of(scope, popover).unwrap();
            let current = host::top_layer_membership(scope, document, 100).unwrap();
            assert_eq!(current.modal_dialogs, vec![dialog_id]);
            assert_eq!(current.popovers, vec![popover_id]);
            assert!(!current.truncated);
            assert_eq!(
                current.tracked_order,
                Some(vec![
                    (dialog_id, host::NativeTopLayerKind::ModalDialog),
                    (popover_id, host::NativeTopLayerKind::Popover),
                ])
            );
            eval(scope, "document.querySelector('#p').hidePopover();document.querySelector('#d').close();document.querySelector('#p').showPopover();document.querySelector('#d').showModal()");
            let reverse = host::top_layer_membership(scope, document, 100).unwrap();
            assert_eq!(
                reverse.tracked_order,
                Some(vec![
                    (popover_id, host::NativeTopLayerKind::Popover),
                    (dialog_id, host::NativeTopLayerKind::ModalDialog),
                ])
            );
            let front = |order: &[(Handle, host::NativeTopLayerKind)]| {
                order
                    .iter()
                    .rev()
                    .map(|(node, _)| if *node == dialog_id { "d" } else { "p" })
                    .chain(["HTML"])
                    .collect::<Vec<_>>()
            };
            assert_eq!(
                serde_json::json!(front(current.tracked_order.as_ref().unwrap())),
                control["result"][0]
            );
            assert_eq!(
                serde_json::json!(front(reverse.tracked_order.as_ref().unwrap())),
                control["result"][1]
            );
            eval(
                scope,
                "document.querySelector('#d').close();document.querySelector('#d').showModal()",
            );
            let reopened = host::top_layer_membership(scope, document, 100).unwrap();
            assert_eq!(
                serde_json::json!(front(reopened.tracked_order.as_ref().unwrap())),
                control["result"][2]
            );
            let limited = host::top_layer_membership(scope, document, 1).unwrap();
            assert_eq!(limited.modal_dialogs, vec![dialog_id]);
            assert!(limited.popovers.is_empty());
            assert!(limited.truncated);
            assert!(limited.tracked_order.is_none());
            eval(
                scope,
                "document.querySelector('#p').remove();document.querySelector('#d').close()",
            );
            let after = host::top_layer_membership(scope, document, 100).unwrap();
            assert!(after.modal_dialogs.is_empty());
            assert!(after.popovers.is_empty());
            DOM.with(|state| {
                state
                    .borrow_mut()
                    .as_mut()
                    .unwrap()
                    .top_layer_work_remaining = 1
            });
            eval(scope, "document.querySelector('#d').showModal();globalThis.q=document.createElement('div');q.popover='manual';document.body.appendChild(q);q.showPopover()");
            // Exhausted history must fail closed until the top layer becomes empty.
            let exhausted = host::top_layer_membership(scope, document, 100).unwrap();
            assert!(!exhausted.cross_kind_order_available && exhausted.tracked_order.is_none());
            eval(
                scope,
                "q.hidePopover();document.querySelector('#d').close()",
            );
            assert!(
                host::top_layer_membership(scope, document, 100)
                    .unwrap()
                    .cross_kind_order_available
            );
            eval(scope, "globalThis.other = document.implementation.createHTMLDocument('other'); document.querySelector('#d').showModal(); other.adoptNode(document.querySelector('#d'))");
            assert!(host::top_layer_membership(scope, document, 100)
                .unwrap()
                .modal_dialogs
                .is_empty());
            let other = object(scope, "other");
            assert!(host::top_layer_membership(scope, other, 100).is_none());
            DOM.with(|state| state.borrow_mut().as_mut().unwrap().browsing_context = false);
            assert!(host::top_layer_membership(scope, document, 100).is_none());
        },
    );
}

#[cfg(feature = "host-internals")]
#[test]
fn native_top_layer_membership_bounds_ancestry_work() {
    use crate::host_internals as host;
    with_page("<!doctype html><body></body>", |scope| {
        eval(scope, "let p = document.body; for (let i=0;i<60;i++) {let d=document.createElement('div'); p.appendChild(d); p=d;} for(let i=0;i<200;i++){let e=document.createElement('div'); e.setAttribute('popover','manual'); p.appendChild(e); e.showPopover();}");
        let document = object(scope, "document");
        assert!(host::top_layer_membership(scope, document, 200).is_none());
        assert!(
            host::top_layer_membership(scope, document, 1)
                .unwrap()
                .truncated
        );
    });
}

#[cfg(feature = "host-internals")]
#[test]
fn restricted_top_layer_candidates_are_structural_only_and_bounded() {
    use crate::host_internals as host;
    with_page(
        "<!doctype html><dialog id=d><div id=p popover=manual></div></dialog>",
        |scope| {
            let document = object(scope, "document");
            let candidates = host::restricted_top_layer_candidates(scope, document).unwrap();
            assert_eq!(candidates.len(), 5);
            DOM.with(|state| {
                state
                    .borrow_mut()
                    .as_mut()
                    .unwrap()
                    .view_transitions
                    .active
                    .push((candidates[0], Vec::new()))
            });
            assert!(host::restricted_top_layer_candidates(scope, document).is_none());
            DOM.with(|state| {
                state
                    .borrow_mut()
                    .as_mut()
                    .unwrap()
                    .view_transitions
                    .active
                    .clear()
            });
            eval(
                scope,
                "let s=document.createElement('style');document.head.appendChild(s)",
            );
            assert!(host::restricted_top_layer_candidates(scope, document).is_none());
            eval(scope, "document.querySelector('style').remove();document.querySelector('#p').attachShadow({mode:'closed'})");
            assert!(host::restricted_top_layer_candidates(scope, document).is_none());
        },
    );
    with_page("<!doctype html><div is=x-thing></div>", |scope| {
        let document = object(scope, "document");
        assert!(host::restricted_top_layer_candidates(scope, document).is_none());
    });
    with_page("<!doctype html><div></div>", |scope| {
        let document = object(scope, "document");
        eval(
            scope,
            "for(let i=0;i<130;i++)document.body.appendChild(document.createElement('span'))",
        );
        assert!(host::restricted_top_layer_candidates(scope, document).is_none());
    });
}

#[cfg(feature = "host-internals")]
#[test]
fn passive_css_effect_index_rejects_script_effect_without_sync() {
    use crate::host_internals as host;
    with_page("<!doctype html><div id=d></div>", |scope| {
        scope.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
        let element = object(scope, "document.querySelector('#d')");
        assert_eq!(host::css_effect_index_empty(scope, element), Some(true));
        eval(scope, "globalThis.a=document.querySelector('#d').animate([{opacity:1},{opacity:0}],1000);void 0");
        assert_eq!(host::css_effect_index_empty(scope, element), Some(false));
        eval(scope, "Object.defineProperty(Array.prototype,'0',{configurable:true,get(){throw Error('guest')}})");
        assert_eq!(host::css_effect_index_empty(scope, element), None);
        eval(scope, "delete Array.prototype[0]");
    });
    with_page("<!doctype html><dialog id=d></dialog>", |scope| {
        scope.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
        let element = object(scope, "document.querySelector('#d')");
        assert_eq!(host::css_effect_index_empty(scope, element), Some(true));
        eval(scope, "globalThis.a=document.querySelector('#d').animate([{opacity:1},{opacity:0}],{duration:1000,pseudoElement:'::backdrop'});void 0");
        assert_eq!(host::css_effect_index_empty(scope, element), Some(false));
    });
}

#[cfg(feature = "host-internals")]
thread_local! {
    static FRAME_REMOVAL_TRACE: std::cell::RefCell<Vec<(bool, bool)>> = const { std::cell::RefCell::new(Vec::new()) };
}
#[cfg(feature = "host-internals")]
fn record_frame_removal<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    node: v8::Local<'s, v8::Object>,
    include_root: bool,
) {
    let key = v8::String::new(scope, "isConnected").unwrap();
    let connected = node.get(scope, key.into()).unwrap().boolean_value(scope);
    FRAME_REMOVAL_TRACE.with(|trace| trace.borrow_mut().push((connected, include_root)));
}

#[cfg(feature = "host-internals")]
#[test]
fn frame_removal_hook_precedes_native_range_and_child_removal() {
    with_page(
        "<!doctype html><body><div id=root><iframe id=frame></iframe></div></body>",
        |scope| {
            FRAME_REMOVAL_TRACE.with(|trace| trace.borrow_mut().clear());
            let context = scope.get_current_context();
            crate::browser_env::host_internals::set_frame_removal_handler(
                context,
                Some(record_frame_removal),
            );
            eval(scope, "const detached=document.createElement('div');detached.remove();const f=document.querySelector('#frame');const r=document.createRange();r.selectNode(f);r.extractContents();");
            assert_eq!(
                FRAME_REMOVAL_TRACE.with(|trace| trace.borrow().clone()),
                vec![(true, true)]
            );
            eval(scope, "document.querySelector('#root').textContent='new'");
            assert_eq!(
                FRAME_REMOVAL_TRACE.with(|trace| trace.borrow().clone()),
                vec![(true, true), (true, false)]
            );
            crate::browser_env::host_internals::set_frame_removal_handler(context, None);
            eval(scope, "document.querySelector('#root').remove()");
            assert_eq!(FRAME_REMOVAL_TRACE.with(|trace| trace.borrow().len()), 2);
        },
    );
}

#[test]
fn trusted_window_unload_uses_document_as_legacy_target() {
    with_page("<!doctype html><body></body>", |scope| {
        eval(scope, "globalThis.unloadEvidence=[];addEventListener('unload',e=>unloadEvidence.push([e.target===document,e.currentTarget===window,e.eventPhase,e.isTrusted]));");
        let event = eval(scope, "globalThis.savedUnload = new Event('unload')")
            .to_object(scope)
            .unwrap();
        let context = scope.get_current_context();
        let target = context.global(scope);
        dispatch_host_event(scope, event, target);
        assert_eq!(json(scope, "unloadEvidence"), "[[true,true,2,true]]");
        assert_eq!(json(scope, "[savedUnload.target===document,savedUnload.currentTarget===window,savedUnload.eventPhase,savedUnload.composedPath().length,savedUnload.isTrusted]"), "[true,true,2,1,true]");
        assert_eq!(
            json(
                scope,
                "(()=>{try{dispatchEvent(savedUnload);return 'none'}catch(e){return e.name}})()"
            ),
            "\"InvalidStateError\""
        );
    });
}

#[cfg(feature = "host-internals")]
#[test]
fn frame_removal_collector_is_ordered_bounded_and_shadow_including() {
    use crate::browser_env::host_internals::{frame_hosts_in_removal_order, FrameRemovalScanError};
    with_page("<!doctype html><body><main id=root><iframe id=first></iframe><div id=host><iframe id=light></iframe></div><iframe id=last></iframe></main></body>", |scope| {
        eval(scope, "document.querySelector('#host').attachShadow({mode:'closed'}).innerHTML='<iframe id=shadow></iframe>'");
        let root = object(scope, "document.querySelector('#root')");
        let frames = frame_hosts_in_removal_order(scope, root, true, &mut 100).unwrap();
        let key = v8::String::new(scope, "id").unwrap();
        let names = frames.iter().map(|frame| frame.get(scope, key.into()).unwrap().to_rust_string_lossy(scope)).collect::<Vec<_>>();
        assert_eq!(names, ["first", "shadow", "light", "last"]);
        assert_eq!(frame_hosts_in_removal_order(scope, root, true, &mut 2).unwrap_err(), FrameRemovalScanError::LimitExceeded);
        let frame = object(scope, "document.querySelector('#first')");
        assert_eq!(frame_hosts_in_removal_order(scope, frame, false, &mut 10).unwrap().len(), 0);
        let detached = object(scope, "document.createElement('div')");
        assert_eq!(frame_hosts_in_removal_order(scope, detached, true, &mut 10).unwrap_err(), FrameRemovalScanError::Disconnected);
    });
}

#[cfg(feature = "host-internals")]
thread_local! { static FRAME_REMOVAL_REENTERING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
#[cfg(feature = "host-internals")]
fn reenter_frame_removal<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    _node: v8::Local<'s, v8::Object>,
    _include_root: bool,
) {
    if FRAME_REMOVAL_REENTERING.with(|state| state.replace(true)) {
        return;
    }
    eval(scope, "document.querySelector('#frame').remove()");
    FRAME_REMOVAL_REENTERING.with(|state| state.set(false));
}

#[cfg(feature = "host-internals")]
#[test]
fn frame_removal_hook_revalidates_reentrant_removal() {
    with_page(
        "<!doctype html><body><div id=root><iframe id=frame></iframe></div></body>",
        |scope| {
            let context = scope.get_current_context();
            crate::browser_env::host_internals::set_frame_removal_handler(
                context,
                Some(reenter_frame_removal),
            );
            assert_eq!(json(scope, "(()=>{try{document.querySelector('#root').removeChild(document.querySelector('#frame'));return 'none'}catch(e){return e.name}})()"), "\"NotFoundError\"");
            crate::browser_env::host_internals::set_frame_removal_handler(context, None);
        },
    );
}

#[cfg(feature = "host-internals")]
fn terminate_frame_removal<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    _node: v8::Local<'s, v8::Object>,
    _include_root: bool,
) {
    let source = v8::String::new(scope, "0").unwrap();
    let script = v8::Script::compile(scope, source, None).unwrap();
    scope.terminate_execution();
    assert!(script.run(scope).is_none());
}

#[cfg(feature = "host-internals")]
#[test]
fn frame_removal_termination_stops_the_tree_mutation() {
    with_page(
        "<!doctype html><body><iframe id=frame></iframe></body>",
        |scope| {
            let context = scope.get_current_context();
            crate::browser_env::host_internals::set_frame_removal_handler(
                context,
                Some(terminate_frame_removal),
            );
            let source =
                v8::String::new(scope, "document.querySelector('#frame').remove()").unwrap();
            let script = v8::Script::compile(scope, source, None).unwrap();
            assert!(script.run(scope).is_none());
            scope.cancel_terminate_execution();
            crate::browser_env::host_internals::set_frame_removal_handler(context, None);
            assert_eq!(
                json(scope, "document.querySelector('#frame').isConnected"),
                "true"
            );
        },
    );
}

#[cfg(feature = "host-internals")]
thread_local! { static FRAME_REMOVAL_OWNER: std::cell::Cell<u8> = const { std::cell::Cell::new(0) }; }
#[cfg(feature = "host-internals")]
fn record_parent_owner<'s, 'i>(
    _scope: &mut v8::PinScope<'s, 'i>,
    _node: v8::Local<'s, v8::Object>,
    _include_root: bool,
) {
    FRAME_REMOVAL_OWNER.with(|owner| owner.set(1));
}
#[cfg(feature = "host-internals")]
fn record_child_owner<'s, 'i>(
    _scope: &mut v8::PinScope<'s, 'i>,
    _node: v8::Local<'s, v8::Object>,
    _include_root: bool,
) {
    FRAME_REMOVAL_OWNER.with(|owner| owner.set(2));
}

#[cfg(feature = "host-internals")]
#[test]
fn frame_removal_hook_uses_current_document_after_adoption() {
    use crate::browser_env::host_internals::set_frame_removal_handler;
    with_page("<!doctype html><body></body>", |scope| {
        FRAME_REMOVAL_OWNER.with(|owner| owner.set(0));
        let parent = scope.get_current_context();
        set_frame_removal_handler(parent, Some(record_parent_owner));
        let child = v8::Context::new(scope, Default::default());
        child.set_security_token(parent.get_security_token(scope));
        {
            let child_scope = &mut v8::ContextScope::new(scope, child);
            crate::browser_env::install_independent_html_checked(
                child_scope,
                "<!doctype html><body></body>",
            );
            set_frame_removal_handler(child, Some(record_child_owner));
        }
        let key = v8::String::new(scope, "childWindowForTest").unwrap();
        let child_global = child.global(scope);
        parent
            .global(scope)
            .create_data_property(scope, key.into(), child_global.into());
        eval(scope, "const adoptedFrame=document.createElement('iframe');childWindowForTest.document.body.appendChild(adoptedFrame);adoptedFrame.remove();");
        assert_eq!(FRAME_REMOVAL_OWNER.with(|owner| owner.get()), 2);
        set_frame_removal_handler(parent, None);
        set_frame_removal_handler(child, None);
    });
}

#[cfg(feature = "host-internals")]
fn reject_frame_removal<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    _node: v8::Local<'s, v8::Object>,
    _include_root: bool,
) {
    let message = v8::String::new(scope, "frame scan failed").unwrap();
    let error = v8::Exception::error(scope, message);
    scope.throw_exception(error);
}

#[cfg(feature = "host-internals")]
#[test]
fn frame_removal_host_error_stops_the_tree_mutation() {
    with_page(
        "<!doctype html><body><iframe id=frame></iframe></body>",
        |scope| {
            let context = scope.get_current_context();
            crate::browser_env::host_internals::set_frame_removal_handler(
                context,
                Some(reject_frame_removal),
            );
            assert_eq!(json(scope, "(()=>{try{document.querySelector('#frame').remove();return 'none'}catch(e){return e.message}})()"), "\"frame scan failed\"");
            crate::browser_env::host_internals::set_frame_removal_handler(context, None);
            assert_eq!(
                json(scope, "document.querySelector('#frame').isConnected"),
                "true"
            );
        },
    );
}

#[cfg(feature = "host-internals")]
#[test]
fn frame_removal_revalidation_uses_shared_bounded_work() {
    use crate::browser_env::host_internals::{
        frame_host_still_in_removal, frame_hosts_in_removal_order, FrameRemovalScanError,
    };
    with_page("<!doctype html><body><main id=root><iframe id=frame></iframe></main><div id=other></div></body>", |scope| {
        let root = object(scope, "document.querySelector('#root')");
        let frame = object(scope, "document.querySelector('#frame')");
        let mut budget = 100;
        let hosts = frame_hosts_in_removal_order(scope, root, true, &mut budget).unwrap();
        assert_eq!(hosts.len(), 1);
        assert!(budget < 100);
        assert!(frame_host_still_in_removal(scope, root, frame, true, &mut budget).unwrap());
        assert!(!frame_host_still_in_removal(scope, frame, frame, false, &mut budget).unwrap());
        eval(scope, "document.querySelector('#other').appendChild(document.querySelector('#frame'))");
        assert!(!frame_host_still_in_removal(scope, root, frame, true, &mut budget).unwrap());
        let mut too_small = 1;
        assert_eq!(frame_host_still_in_removal(scope, root, frame, true, &mut too_small).unwrap_err(), FrameRemovalScanError::LimitExceeded);
    });
}

#[cfg(feature = "host-internals")]
#[test]
fn frame_removal_host_error_aborts_common_mutators() {
    for script in [
        "document.querySelector('#root').removeChild(document.querySelector('#frame'))",
        "document.querySelector('#root').replaceChildren()",
        "document.body.appendChild(document.querySelector('#frame'))",
        "document.querySelector('#root').innerHTML=''",
    ] {
        with_page(
            "<!doctype html><body><div id=root><iframe id=frame></iframe></div></body>",
            |scope| {
                let context = scope.get_current_context();
                crate::browser_env::host_internals::set_frame_removal_handler(
                    context,
                    Some(reject_frame_removal),
                );
                let source = format!(
                    "(()=>{{try{{{script};return 'none'}}catch(e){{return e.message}}}})()"
                );
                assert_eq!(json(scope, &source), "\"frame scan failed\"");
                crate::browser_env::host_internals::set_frame_removal_handler(context, None);
                assert_eq!(
                    json(scope, "document.querySelector('#frame').parentNode.id"),
                    "\"root\""
                );
            },
        );
    }
}

#[cfg(feature = "host-internals")]
#[test]
fn frame_removal_hook_runs_before_adoption_and_revalidates() {
    with_page(
        "<!doctype html><body><div id=root><iframe id=frame></iframe></div></body>",
        |scope| {
            FRAME_REMOVAL_TRACE.with(|trace| trace.borrow_mut().clear());
            let context = scope.get_current_context();
            crate::browser_env::host_internals::set_frame_removal_handler(
                context,
                Some(record_frame_removal),
            );
            assert_eq!(json(scope, "(()=>{const target=document.implementation.createHTMLDocument('');const f=document.querySelector('#frame');return target.adoptNode(f)===f&&f.ownerDocument===target&&!f.isConnected})()"), "true");
            assert_eq!(
                FRAME_REMOVAL_TRACE.with(|trace| trace.borrow().clone()),
                vec![(true, true)]
            );
            crate::browser_env::host_internals::set_frame_removal_handler(context, None);
        },
    );
    with_page(
        "<!doctype html><body><div id=root><iframe id=frame></iframe></div></body>",
        |scope| {
            let context = scope.get_current_context();
            crate::browser_env::host_internals::set_frame_removal_handler(
                context,
                Some(reenter_frame_removal),
            );
            assert_eq!(json(scope, "(()=>{const target=document.implementation.createHTMLDocument('');try{target.adoptNode(document.querySelector('#frame'));return 'none'}catch(e){return e.name}})()"), "\"NotFoundError\"");
            crate::browser_env::host_internals::set_frame_removal_handler(context, None);
        },
    );
}

#[cfg(feature = "host-internals")]
#[test]
fn frame_removal_host_error_aborts_adoption() {
    with_page(
        "<!doctype html><body><div id=root><iframe id=frame></iframe></div></body>",
        |scope| {
            let context = scope.get_current_context();
            crate::browser_env::host_internals::set_frame_removal_handler(
                context,
                Some(reject_frame_removal),
            );
            assert_eq!(json(scope, "(()=>{const target=document.implementation.createHTMLDocument('');try{target.adoptNode(document.querySelector('#frame'));return 'none'}catch(e){return e.message}})()"), "\"frame scan failed\"");
            crate::browser_env::host_internals::set_frame_removal_handler(context, None);
            assert_eq!(
                json(scope, "document.querySelector('#frame').parentNode.id"),
                "\"root\""
            );
        },
    );
}

#[cfg(feature = "host-internals")]
fn no_frame_interest<'s, 'i>(_scope: &mut v8::PinScope<'s, 'i>) -> bool {
    false
}

#[cfg(feature = "host-internals")]
#[test]
fn frame_removal_interest_skips_unneeded_callbacks() {
    with_page(
        "<!doctype html><body><div id=root><iframe id=frame></iframe></div></body>",
        |scope| {
            use crate::browser_env::host_internals::{
                set_frame_removal_handler, set_frame_removal_interest,
            };
            let context = scope.get_current_context();
            set_frame_removal_handler(context, Some(reject_frame_removal));
            set_frame_removal_interest(context, Some(no_frame_interest));
            assert_eq!(json(scope, "(()=>{document.querySelector('#frame').remove();return !document.querySelector('#frame')})()"), "true");
            set_frame_removal_interest(context, None);
            set_frame_removal_handler(context, None);
        },
    );
}

#[cfg(feature = "host-internals")]
#[test]
fn frame_adoption_host_error_finishes_focusout_before_retry() {
    with_page(
        "<!doctype html><body><div id=root><input id=input><iframe id=frame></iframe></div></body>",
        |scope| {
            eval(scope, "globalThis.focusLog=[];const input=document.querySelector('#input');input.addEventListener('blur',()=>focusLog.push('blur'));input.addEventListener('focusout',()=>focusLog.push('focusout'));input.focus();globalThis.target=document.implementation.createHTMLDocument('');");
            let context = scope.get_current_context();
            crate::browser_env::host_internals::set_frame_removal_handler(
                context,
                Some(reject_frame_removal),
            );
            assert_eq!(json(scope,"(()=>{try{target.adoptNode(document.querySelector('#root'));return 'none'}catch(e){return e.message}})()"),"\"frame scan failed\"");
            assert_eq!(json(scope, "focusLog"), "[\"blur\",\"focusout\"]");
            assert_eq!(
                json(scope, "document.querySelector('#root').isConnected"),
                "true"
            );
            crate::browser_env::host_internals::set_frame_removal_handler(context, None);
            assert_eq!(json(scope,"(()=>{document.querySelector('#input').focus();target.adoptNode(document.querySelector('#root'));return focusLog})()"),"[\"blur\",\"focusout\",\"blur\",\"focusout\"]");
        },
    );
}

#[cfg(feature = "host-internals")]
#[test]
fn frame_adoption_termination_stops_mutation_and_allows_retry() {
    with_page(
        "<!doctype html><body><div id=root><input id=input><iframe id=frame></iframe></div></body>",
        |scope| {
            eval(scope, "globalThis.focusLog=[];const input=document.querySelector('#input');input.addEventListener('blur',()=>focusLog.push('blur'));input.addEventListener('focusout',()=>focusLog.push('focusout'));input.focus();globalThis.target=document.implementation.createHTMLDocument('');");
            let context = scope.get_current_context();
            crate::browser_env::host_internals::set_frame_removal_handler(
                context,
                Some(terminate_frame_removal),
            );
            let source =
                v8::String::new(scope, "target.adoptNode(document.querySelector('#root'))")
                    .unwrap();
            let script = v8::Script::compile(scope, source, None).unwrap();
            assert!(script.run(scope).is_none());
            scope.cancel_terminate_execution();
            crate::browser_env::host_internals::set_frame_removal_handler(context, None);
            assert_eq!(
                json(scope, "document.querySelector('#root').isConnected"),
                "true"
            );
            assert_eq!(json(scope, "focusLog"), "[\"blur\"]");
            assert_eq!(json(scope,"(()=>{document.querySelector('#input').focus();target.adoptNode(document.querySelector('#root'));return focusLog})()"),"[\"blur\",\"blur\",\"focusout\"]");
        },
    );
}

#[cfg(feature = "host-internals")]
fn reenter_outer_html_removal<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    _node: v8::Local<'s, v8::Object>,
    _include_root: bool,
) {
    if FRAME_REMOVAL_REENTERING.with(|state| state.replace(true)) {
        return;
    }
    eval(scope, "document.querySelector('#root').remove()");
    FRAME_REMOVAL_REENTERING.with(|state| state.set(false));
}

#[cfg(feature = "host-internals")]
#[test]
fn frame_removal_hook_runs_before_outer_html_and_revalidates() {
    with_page(
        "<!doctype html><body><div id=root><iframe id=frame></iframe></div></body>",
        |scope| {
            FRAME_REMOVAL_TRACE.with(|trace| trace.borrow_mut().clear());
            let context = scope.get_current_context();
            crate::browser_env::host_internals::set_frame_removal_handler(
                context,
                Some(record_frame_removal),
            );
            assert_eq!(json(scope,"(()=>{document.querySelector('#root').outerHTML='<p id=replacement>ok</p>';return document.querySelector('#replacement').textContent})()"),"\"ok\"");
            assert_eq!(
                FRAME_REMOVAL_TRACE.with(|trace| trace.borrow().clone()),
                vec![(true, true)]
            );
            // The one-shot outerHTML precheck must not skip the next ordinary replacement.
            eval(scope, "const next=document.createElement('div');next.innerHTML='<iframe></iframe>';document.body.appendChild(next);document.body.replaceChild(document.createElement('p'),next);");
            assert_eq!(
                FRAME_REMOVAL_TRACE.with(|trace| trace.borrow().clone()),
                vec![(true, true), (true, true)]
            );
            crate::browser_env::host_internals::set_frame_removal_handler(context, None);
        },
    );
    with_page(
        "<!doctype html><body><div id=root><iframe id=frame></iframe></div></body>",
        |scope| {
            let context = scope.get_current_context();
            crate::browser_env::host_internals::set_frame_removal_handler(
                context,
                Some(reenter_outer_html_removal),
            );
            assert_eq!(json(scope,"(()=>{try{document.querySelector('#root').outerHTML='<p id=replacement>ok</p>';return 'none'}catch(e){return e.name}})()"),"\"NotFoundError\"");
            crate::browser_env::host_internals::set_frame_removal_handler(context, None);
            assert_eq!(
                json(scope, "document.querySelector('#replacement')===null"),
                "true"
            );
        },
    );
    with_page(
        "<!doctype html><body><div id=root><iframe id=frame></iframe></div></body>",
        |scope| {
            let context = scope.get_current_context();
            crate::browser_env::host_internals::set_frame_removal_handler(
                context,
                Some(reject_frame_removal),
            );
            assert_eq!(json(scope,"(()=>{try{document.querySelector('#root').outerHTML='<p>no</p>';return 'none'}catch(e){return e.message}})()"),"\"frame scan failed\"");
            crate::browser_env::host_internals::set_frame_removal_handler(context, None);
            assert_eq!(
                json(scope, "document.querySelector('#frame').isConnected"),
                "true"
            );
        },
    );
}

#[cfg(feature = "host-internals")]
fn record_outer_html_unload<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    _node: v8::Local<'s, v8::Object>,
    _include_root: bool,
) {
    eval(scope, "focusLog.push('unload')");
}

#[cfg(feature = "host-internals")]
#[test]
fn frame_outer_html_orders_focus_before_unload_and_stops_on_termination() {
    with_page(
        "<!doctype html><body><div id=root><input id=input><iframe id=frame></iframe></div></body>",
        |scope| {
            eval(scope, "globalThis.focusLog=[];const input=document.querySelector('#input');input.addEventListener('blur',()=>focusLog.push('blur'));input.addEventListener('focusout',()=>focusLog.push('focusout'));input.focus();");
            let context = scope.get_current_context();
            crate::browser_env::host_internals::set_frame_removal_handler(
                context,
                Some(record_outer_html_unload),
            );
            eval(
                scope,
                "document.querySelector('#root').outerHTML='<p>done</p>'",
            );
            assert_eq!(
                json(scope, "focusLog"),
                "[\"blur\",\"focusout\",\"unload\"]"
            );
            crate::browser_env::host_internals::set_frame_removal_handler(context, None);
        },
    );
    with_page(
        "<!doctype html><body><div id=root><iframe id=frame></iframe></div></body>",
        |scope| {
            let context = scope.get_current_context();
            crate::browser_env::host_internals::set_frame_removal_handler(
                context,
                Some(terminate_frame_removal),
            );
            let source = v8::String::new(
                scope,
                "document.querySelector('#root').outerHTML='<p>no</p>'",
            )
            .unwrap();
            let script = v8::Script::compile(scope, source, None).unwrap();
            assert!(script.run(scope).is_none());
            scope.cancel_terminate_execution();
            crate::browser_env::host_internals::set_frame_removal_handler(context, None);
            assert_eq!(
                json(scope, "document.querySelector('#frame').isConnected"),
                "true"
            );
        },
    );
}

#[cfg(feature = "host-internals")]
#[test]
fn frame_removal_hook_covers_text_writes_and_aborts_on_error() {
    for (tag, property) in [("script", "text"), ("div", "outerText")] {
        with_page("<!doctype html><body></body>", |scope| {
            assert_eq!(json(scope, &format!("(()=>{{const n=document.createElement('{tag}');n.id='target';document.body.appendChild(n);n.appendChild(document.createElement('iframe'));return n.firstChild.isConnected}})()")), "true");
            FRAME_REMOVAL_TRACE.with(|trace| trace.borrow_mut().clear());
            let context = scope.get_current_context();
            crate::browser_env::host_internals::set_frame_removal_handler(
                context,
                Some(record_frame_removal),
            );
            assert_eq!(json(scope, &format!("(()=>{{document.querySelector('#target').{property}='hello';return document.querySelector('iframe')===null}})()")), "true");
            assert_eq!(
                FRAME_REMOVAL_TRACE.with(|trace| trace.borrow().clone()),
                vec![(true, property == "outerText")],
                "{property}"
            );
            crate::browser_env::host_internals::set_frame_removal_handler(context, None);
        });
    }
    for (tag, property) in [("script", "text")] {
        with_page("<!doctype html><body></body>", |scope| {
            json(scope, &format!("(()=>{{const n=document.createElement('{tag}');n.id='target';document.body.appendChild(n);n.appendChild(document.createElement('iframe'))}})()"));
            let context = scope.get_current_context();
            crate::browser_env::host_internals::set_frame_removal_handler(
                context,
                Some(reject_frame_removal),
            );
            assert_eq!(json(scope, &format!("(()=>{{try{{document.querySelector('#target').{property}='hello';return 'none'}}catch(e){{return e.message}}}})()")), "\"frame scan failed\"");
            crate::browser_env::host_internals::set_frame_removal_handler(context, None);
            assert_eq!(
                json(scope, "document.querySelector('iframe').isConnected"),
                "true"
            );
        });
    }
}

#[cfg(feature = "host-internals")]
fn append_frame_during_text_removal<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    _node: v8::Local<'s, v8::Object>,
    _include_root: bool,
) {
    eval(
        scope,
        "document.querySelector('#target').append(document.createElement('iframe'))",
    );
}

#[cfg(feature = "host-internals")]
#[test]
fn frame_script_text_removes_new_child_added_by_unload() {
    with_page("<!doctype html><body></body>", |scope| {
        eval(scope, "let target=document.createElement('script');target.id='target';document.body.append(target);target.append(document.createElement('iframe'))");
        let context = scope.get_current_context();
        crate::browser_env::host_internals::set_frame_removal_handler(
            context,
            Some(append_frame_during_text_removal),
        );
        assert_eq!(
            json(scope, "(()=>{target.text='end';return target.innerHTML})()"),
            "\"end\""
        );
        crate::browser_env::host_internals::set_frame_removal_handler(context, None);
    });
}

#[cfg(feature = "host-internals")]
#[test]
fn frame_inner_text_stages_removal_and_keeps_added_child() {
    with_page(
        "<!doctype html><body><div id=target><iframe></iframe></div></body>",
        |scope| {
            eval(scope, "const target=document.querySelector('#target');const mo=new MutationObserver(()=>{});mo.observe(target,{childList:true})");
            let context = scope.get_current_context();
            crate::browser_env::host_internals::set_frame_removal_handler(
                context,
                Some(append_frame_during_text_removal),
            );
            assert_eq!(json(scope, "(()=>{target.innerText='end';return [target.innerHTML,mo.takeRecords().map(r=>[Array.from(r.addedNodes,n=>n.nodeName),Array.from(r.removedNodes,n=>n.nodeName),r.previousSibling?.nodeName??null,r.nextSibling?.nodeName??null])]})()"), "[\"<iframe></iframe>end\",[[[],[\"IFRAME\"],null,null],[[\"IFRAME\",\"#text\"],[],\"IFRAME\",null]]]");
            crate::browser_env::host_internals::set_frame_removal_handler(context, None);
        },
    );
}

#[cfg(feature = "host-internals")]
fn move_child_during_text_removal<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    _: v8::Local<'s, v8::Object>,
    _: bool,
) {
    if FRAME_REMOVAL_REENTERING.with(|state| state.replace(true)) {
        return;
    }
    eval(
        scope,
        "document.querySelector('aside').append(document.querySelector('b'))",
    );
    FRAME_REMOVAL_REENTERING.with(|state| state.set(false));
}
#[cfg(feature = "host-internals")]
fn reorder_child_during_text_removal<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    _: v8::Local<'s, v8::Object>,
    _: bool,
) {
    if FRAME_REMOVAL_REENTERING.with(|state| state.replace(true)) {
        return;
    }
    eval(scope, "(()=>{let root=document.querySelector('#target');root.insertBefore(root.querySelector('i'),root.querySelector('b'))})()");
    FRAME_REMOVAL_REENTERING.with(|state| state.set(false));
}
#[cfg(feature = "host-internals")]
#[test]
fn frame_inner_text_stages_moved_and_reordered_children() {
    for (handler, expected) in [
        (move_child_during_text_removal as crate::browser_env::host_internals::FrameRemovalHandler, "[\"end\",\"<b>B</b>\",\"DIV\",0,[[[],[\"IFRAME\",\"B\",\"I\"],null,null],[[],[\"B\"],\"IFRAME\",\"I\"],[[\"#text\"],[],null,null]]]"),
        (reorder_child_during_text_removal as crate::browser_env::host_internals::FrameRemovalHandler, "[\"end\",\"\",\"DIV\",0,[[[],[\"IFRAME\",\"B\",\"I\"],null,null],[[],[\"I\"],\"B\",null],[[\"I\"],[],\"IFRAME\",\"B\"],[[\"#text\"],[],null,null]]]"),
    ] {
        with_page("<!doctype html><body><div id=target><iframe></iframe><b>B</b><i>I</i></div><aside></aside></body>", |scope| {
            eval(scope, "const target=document.querySelector('#target'),b=target.querySelector('b'),range=document.createRange(),mo=new MutationObserver(()=>{});range.setStart(b.firstChild,1);range.collapse(true);mo.observe(target,{childList:true})");
            let context=scope.get_current_context();
            crate::browser_env::host_internals::set_frame_removal_handler(context,Some(handler));
            assert_eq!(json(scope,"(()=>{target.innerText='end';return [target.innerHTML,document.querySelector('aside').innerHTML,range.startContainer.nodeName,range.startOffset,mo.takeRecords().map(r=>[Array.from(r.addedNodes,n=>n.nodeName),Array.from(r.removedNodes,n=>n.nodeName),r.previousSibling?.nodeName??null,r.nextSibling?.nodeName??null])]})()"),expected);
            crate::browser_env::host_internals::set_frame_removal_handler(context,None);
        });
    }
}

#[cfg(feature = "host-internals")]
#[test]
fn frame_inner_text_aborts_and_can_retry() {
    for terminating in [false, true] {
        with_page(
            "<!doctype html><body><div id=target><iframe></iframe><b>B</b></div></body>",
            |scope| {
                eval(scope,"const target=document.querySelector('#target'),b=target.querySelector('b'),range=document.createRange(),mo=new MutationObserver(()=>{});range.setStart(b.firstChild,1);range.collapse(true);mo.observe(target,{childList:true})");
                let context = scope.get_current_context();
                let handler = if terminating {
                    terminate_frame_removal
                } else {
                    reject_frame_removal
                };
                crate::browser_env::host_internals::set_frame_removal_handler(
                    context,
                    Some(handler),
                );
                if terminating {
                    let source = v8::String::new(scope, "target.innerText='end'").unwrap();
                    let script = v8::Script::compile(scope, source, None).unwrap();
                    assert!(script.run(scope).is_none());
                    scope.cancel_terminate_execution();
                } else {
                    assert_eq!(
                        json(
                            scope,
                            "(()=>{try{target.innerText='end'}catch(e){return e.message}})()"
                        ),
                        "\"frame scan failed\""
                    );
                }
                crate::browser_env::host_internals::set_frame_removal_handler(context, None);
                assert_eq!(
                    json(
                        scope,
                        "[target.children.length,range.startContainer.nodeName,range.startOffset]"
                    ),
                    "[2,\"#text\",1]"
                );
                assert_eq!(json(scope,"(()=>{mo.takeRecords();target.innerText='end';return [target.innerHTML,range.startContainer.nodeName,range.startOffset,mo.takeRecords().length]})()"),"[\"end\",\"DIV\",0,1]", "terminating={terminating}");
            },
        );
    }
}

#[cfg(feature = "host-internals")]
#[test]
fn frame_xml_markup_uses_checked_removal_after_parse() {
    for (property, root) in [("innerHTML", false), ("outerHTML", true)] {
        crate::browser_env::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_independent_xml_checked(scope, "<html xmlns='http://www.w3.org/1999/xhtml'><body><div id='target'><iframe/></div></body></html>", "application/xhtml+xml", "utf-8").unwrap();
        crate::browser_env::host_internals::set_frame_removal_handler(
            context,
            Some(record_frame_removal),
        );
        FRAME_REMOVAL_TRACE.with(|trace| trace.borrow_mut().clear());
        assert_eq!(json(scope, &format!("(()=>{{try{{document.getElementById('target').{property}='<bad>';return 'none'}}catch(e){{return e.name}}}})()")),"\"SyntaxError\"");
        assert!(FRAME_REMOVAL_TRACE.with(|trace| trace.borrow().is_empty()));
        assert_eq!(json(scope, &format!("(()=>{{document.getElementById('target').{property}='<p>ok</p>';return document.querySelector('p').textContent}})()")),"\"ok\"");
        assert_eq!(
            FRAME_REMOVAL_TRACE.with(|trace| trace.borrow().clone()),
            vec![(true, root)]
        );
        crate::browser_env::host_internals::set_frame_removal_handler(context, None);
        reset();
    }
}

#[cfg(feature = "host-internals")]
#[test]
fn frame_inner_html_stages_removal_and_keeps_added_child() {
    with_page(
        "<!doctype html><body><div id=target><iframe></iframe></div></body>",
        |scope| {
            eval(scope, "const target=document.querySelector('#target'),mo=new MutationObserver(()=>{});mo.observe(target,{childList:true})");
            let context = scope.get_current_context();
            crate::browser_env::host_internals::set_frame_removal_handler(
                context,
                Some(append_frame_during_text_removal),
            );
            assert_eq!(json(scope,"(()=>{target.innerHTML='end';return [target.innerHTML,mo.takeRecords().map(r=>[Array.from(r.addedNodes,n=>n.nodeName),Array.from(r.removedNodes,n=>n.nodeName),r.previousSibling?.nodeName??null,r.nextSibling?.nodeName??null])]})()"),"[\"<iframe></iframe>end\",[[[],[\"IFRAME\"],null,null],[[\"IFRAME\",\"#text\"],[],\"IFRAME\",null]]]");
            crate::browser_env::host_internals::set_frame_removal_handler(context, None);
        },
    );
}

#[cfg(feature = "host-internals")]
fn adopt_target_during_markup<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    _: v8::Local<'s, v8::Object>,
    _: bool,
) {
    if FRAME_REMOVAL_REENTERING.with(|state| state.replace(true)) {
        return;
    }
    eval(scope, "targetDoc.adoptNode(target)");
    FRAME_REMOVAL_REENTERING.with(|state| state.set(false));
}
#[cfg(feature = "host-internals")]
#[test]
fn frame_inner_html_survives_target_adoption() {
    with_page(
        "<!doctype html><body><div id=target><iframe></iframe></div></body>",
        |scope| {
            eval(scope, "const target=document.querySelector('#target'),targetDoc=document.implementation.createHTMLDocument(),log=[];customElements.define('x-probe',class extends HTMLElement{constructor(){super();log.push('construct')}connectedCallback(){log.push('connect')}adoptedCallback(){log.push('adopt')}})");
            let context = scope.get_current_context();
            crate::browser_env::host_internals::set_frame_removal_handler(
                context,
                Some(adopt_target_during_markup),
            );
            assert_eq!(json(scope,"(()=>{target.innerHTML='<template><span>ok</span></template><x-probe></x-probe>';return [target.ownerDocument===targetDoc,target.innerHTML,target.querySelector('template')?.content.firstChild?.textContent??null,log]})()"),"[true,\"<template><span>ok</span></template><x-probe></x-probe>\",\"ok\",[\"construct\"]]");
            crate::browser_env::host_internals::set_frame_removal_handler(context, None);
        },
    );
}

#[cfg(feature = "host-internals")]
#[test]
fn frame_xml_markup_aborts_and_can_retry() {
    for property in ["innerHTML", "outerHTML"] {
        crate::browser_env::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope,isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_independent_xml_checked(scope,"<html xmlns='http://www.w3.org/1999/xhtml'><body><div id='target'><iframe/></div></body></html>","application/xhtml+xml","utf-8").unwrap();
        crate::browser_env::host_internals::set_frame_removal_handler(
            context,
            Some(reject_frame_removal),
        );
        assert_eq!(json(scope,&format!("(()=>{{try{{document.getElementById('target').{property}='<p>ok</p>';return 'none'}}catch(e){{return e.message}}}})()")),"\"frame scan failed\"");
        crate::browser_env::host_internals::set_frame_removal_handler(context, None);
        assert_eq!(
            json(scope, "document.querySelector('iframe').isConnected"),
            "true"
        );
        assert_eq!(json(scope,&format!("(()=>{{document.getElementById('target').{property}='<p>ok</p>';return document.querySelector('p').textContent}})()")),"\"ok\"");
        reset();
    }
}

#[cfg(feature = "host-internals")]
#[test]
fn frame_xml_inner_html_revalidates_adopted_target() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope,isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_xml_checked(scope,"<html xmlns='http://www.w3.org/1999/xhtml'><body><div id='target'><iframe/><b>B</b></div></body></html>","application/xhtml+xml","utf-8").unwrap();
    eval(scope,"const target=document.getElementById('target'),targetDoc=document.implementation.createHTMLDocument(),b=target.lastChild,range=document.createRange(),mo=new MutationObserver(()=>{});range.setStart(b.firstChild,1);range.collapse(true);mo.observe(target,{childList:true})");
    crate::browser_env::host_internals::set_frame_removal_handler(
        context,
        Some(adopt_target_during_markup),
    );
    assert_eq!(json(scope,"(()=>{target.innerHTML='<p>ok</p>';return [target.ownerDocument===targetDoc,target.innerHTML,range.startContainer.nodeName,range.startOffset,mo.takeRecords().map(r=>[Array.from(r.addedNodes,n=>n.nodeName),Array.from(r.removedNodes,n=>n.nodeName)])]})()"),"[true,\"<p>ok</p>\",\"body\",0,[[[\"P\"],[\"IFRAME\",\"B\"]]]]");
    crate::browser_env::host_internals::set_frame_removal_handler(context, None);
    reset();
}

#[cfg(feature = "host-internals")]
fn define_element_during_markup<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    _: v8::Local<'s, v8::Object>,
    _: bool,
) {
    eval(scope, "log.push('unload');customElements.define('x-late',class extends HTMLElement{constructor(){super();log.push('construct')}connectedCallback(){log.push('connected')}})");
}
#[cfg(feature = "host-internals")]
#[test]
fn frame_inner_html_respects_reentrant_custom_element_definition() {
    with_page(
        "<!doctype html><body><div id=target><iframe></iframe></div></body>",
        |scope| {
            eval(
                scope,
                "const target=document.querySelector('#target'),log=[]",
            );
            let context = scope.get_current_context();
            crate::browser_env::host_internals::set_frame_removal_handler(
                context,
                Some(define_element_during_markup),
            );
            assert_eq!(
                json(
                    scope,
                    "(()=>{target.innerHTML='<x-late></x-late>';return log})()"
                ),
                "[\"unload\",\"construct\",\"connected\"]"
            );
            crate::browser_env::host_internals::set_frame_removal_handler(context, None);
        },
    );
}
#[cfg(feature = "host-internals")]
#[test]
fn frame_inner_html_does_not_upgrade_after_host_abort() {
    with_page(
        "<!doctype html><body><div id=target><iframe></iframe></div></body>",
        |scope| {
            eval(scope,"const target=document.querySelector('#target'),log=[];customElements.define('x-abort',class extends HTMLElement{constructor(){super();log.push('construct')}})");
            let context = scope.get_current_context();
            crate::browser_env::host_internals::set_frame_removal_handler(
                context,
                Some(reject_frame_removal),
            );
            assert_eq!(json(scope,"(()=>{try{target.innerHTML='<x-abort></x-abort>'}catch(e){return [e.message,log,target.firstChild.nodeName]}})()"),"[\"frame scan failed\",[],\"IFRAME\"]");
            crate::browser_env::host_internals::set_frame_removal_handler(context, None);
        },
    );
}

#[cfg(feature = "host-internals")]
#[test]
fn frame_inner_html_scoped_registry_during_adoption() {
    with_page("<!doctype html><body></body>", |scope| {
        eval(scope,"const log=[],reg=new CustomElementRegistry();reg.define('x-scope',class extends HTMLElement{constructor(){super();log.push('construct')}});const targetDoc=document.implementation.createHTMLDocument(),host=document.createElement('div'),shadow=host.attachShadow({mode:'open',customElementRegistry:reg}),target=document.createElement('section'),frame=document.createElement('iframe');document.body.append(host);shadow.append(target);target.append(frame)");
        let context = scope.get_current_context();
        crate::browser_env::host_internals::set_frame_removal_handler(
            context,
            Some(adopt_target_during_markup),
        );
        assert_eq!(json(scope,"(()=>{target.innerHTML='<x-scope></x-scope>';return [log,target.ownerDocument===targetDoc,target.innerHTML]})()"),"[[],true,\"<x-scope></x-scope>\"]");
        crate::browser_env::host_internals::set_frame_removal_handler(context, None);
    });
}

#[cfg(feature = "host-internals")]
fn record_unload_for_markup<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    _: v8::Local<'s, v8::Object>,
    _: bool,
) {
    eval(scope, "log.push('unload')");
}
#[cfg(feature = "host-internals")]
#[test]
fn frame_inner_html_upgrades_after_unload() {
    with_page(
        "<!doctype html><body><div id=target><iframe></iframe></div></body>",
        |scope| {
            eval(scope,"const target=document.querySelector('#target'),log=[];customElements.define('x-before',class extends HTMLElement{constructor(){super();log.push('construct')}connectedCallback(){log.push('connected')}})");
            let context = scope.get_current_context();
            crate::browser_env::host_internals::set_frame_removal_handler(
                context,
                Some(record_unload_for_markup),
            );
            assert_eq!(
                json(
                    scope,
                    "(()=>{target.innerHTML='<x-before></x-before>';return log})()"
                ),
                "[\"unload\",\"construct\",\"connected\"]"
            );
            crate::browser_env::host_internals::set_frame_removal_handler(context, None);
        },
    );
}
#[cfg(feature = "host-internals")]
fn deny_window_unload<'s, 'i>(_scope: &mut v8::PinScope<'s, 'i>) -> bool {
    false
}

#[cfg(feature = "host-internals")]
#[test]
fn window_unload_registration_obeys_host_policy() {
    with_page("<!doctype html><body></body>", |scope| {
        let context = scope.get_current_context();
        crate::browser_env::host_internals::set_window_unload_allowed(
            context,
            Some(deny_window_unload),
        );
        assert_eq!(json(scope, "(()=>{let calls=0;const fn=()=>calls++;window.onunload=fn;window.addEventListener('unload',fn);document.addEventListener('unload',fn);document.body.addEventListener('unload',fn);const t=new EventTarget();t.addEventListener('unload',fn);window.dispatchEvent(new Event('unload'));document.dispatchEvent(new Event('unload'));document.body.dispatchEvent(new Event('unload'));t.dispatchEvent(new Event('unload'));return [window.onunload,calls]})()"), "[null,0]");
        crate::browser_env::host_internals::set_window_unload_allowed(context, None);
        assert_eq!(json(scope, "(()=>{let calls=0;const fn=()=>calls++;window.onunload=fn;window.addEventListener('unload',fn);window.dispatchEvent(new Event('unload'));return [window.onunload===fn,calls]})()"), "[true,2]");
    });
}

#[test]
fn canvas_pattern_checks_required_arguments_and_receiver_owner() {
    let answer = canvas_host_probe(
        r#"(() => {
      const host=__canvasRestoreHost,src=document.createElement('canvas');src.width=src.height=1;
      src.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray([1,2,3,255]),1,1),0,0);
      const a=document.createElement('canvas'),b=document.createElement('canvas'),ac=a.getContext('2d'),bc=b.getContext('2d');
      let missing,illegal;try{ac.createPattern(src)}catch(e){missing=e.name}
      try{ac.createPattern.call({},src,'repeat')}catch(e){illegal=e.name}
      const frame=document.createElement('iframe');document.body.append(frame);frame.contentDocument.adoptNode(a);
      ac.fillStyle=bc.createPattern.call(ac,src,'repeat');ac.fillRect(0,0,1,1);
      document.adoptNode(a);let blocked=false;try{host.snapshotJSON(ac)}catch(e){blocked=e.name==='NotSupportedError'}
      frame.contentDocument.adoptNode(a);bc.fillStyle=ac.createPattern.call(bc,src,'repeat');bc.fillRect(0,0,1,1);
      const rows=JSON.parse(host.snapshotJSON(bc));
      return [missing,illegal,blocked,rows[0][2].__canvasPattern.rgba];
    })()"#,
    );
    assert_eq!(answer, r#"["TypeError","TypeError",true,[1,2,3,255]]"#);
}

#[test]
fn canvas_pattern_private_rectangle_sources_match_chrome158() {
    use sha2::Digest;
    let probe = include_str!("canvas_source_rects_probe.js");
    let control: serde_json::Value =
        serde_json::from_str(include_str!("canvas_source_rects_chrome158.json")).unwrap();
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(probe.as_bytes())),
        control["probeSha256"]
    );
    let answer = canvas_host_probe(probe);
    let encoded: String = serde_json::from_str(&answer).unwrap();
    let snapshots: Vec<String> = serde_json::from_str(&encoded).unwrap();
    assert_eq!(snapshots.len(), control["result"].as_array().unwrap().len());
    for (index, snapshot) in snapshots.iter().enumerate() {
        let actual = turbo_dom_raster::canvas_ops_rgba(4, 2, snapshot).unwrap();
        let expected: Vec<u8> = serde_json::from_value(control["result"][index].clone()).unwrap();
        assert_eq!(actual, expected, "source case {index}");
    }
}

#[test]
fn canvas_pattern_rectangle_source_uses_private_proof_and_resets() {
    let answer = canvas_host_probe(
        r##"(() => {
      const host=__canvasRestoreHost,src=document.createElement('canvas');src.width=src.height=2;
      const ctx=src.getContext('2d');ctx.fillStyle='#ff0000';ctx.fillRect(0,0,2,2);
      ctx._ops[0][1][0]=200;ctx._ops[0][2]='#0000ff';
      const first=host.snapshotPatternSource(src);first.rgba[0]=4;
      const copied=host.snapshotPatternSource(src).rgba;
      ctx.fillRect(.5,0,1,1);const unknown=host.snapshotPatternSource(src)===null;
      src.width=2;ctx.fillStyle='#00ff00';ctx.fillRect(0,0,1,1);
      return [copied,unknown,host.snapshotPatternSource(src).rgba];
    })()"##,
    );
    assert_eq!(
        answer,
        r#"[[255,0,0,255,255,0,0,255,255,0,0,255,255,0,0,255],true,[0,255,0,255,0,0,0,0,0,0,0,0,0,0,0,0]]"#
    );
}

#[test]
fn canvas_pattern_rectangle_sources_keep_origin_and_size_gates() {
    let answer = canvas_host_probe(
        r#"(() => {
      const host=__canvasRestoreHost,frame=document.createElement('iframe');document.body.append(frame);
      const src=frame.contentDocument.createElement('canvas');src.width=src.height=1;
      src.getContext('2d').fillRect(0,0,1,1);
      const dest=document.createElement('canvas').getContext('2d');dest.fillStyle=dest.createPattern(src,'repeat');dest.fillRect(0,0,1,1);
      let denied=false;try{host.snapshotJSON(dest)}catch(e){denied=e.name==='NotSupportedError'}
      const large=document.createElement('canvas');large.width=1025;large.height=1024;large.getContext('2d').fillRect(0,0,1,1);
      const busy=document.createElement('canvas');busy.width=busy.height=1;const ctx=busy.getContext('2d');for(let i=0;i<1025;i++)ctx.fillRect(0,0,1,1);
      return [denied,host.snapshotPatternSource(large)===null,host.snapshotPatternSource(busy)===null];
    })()"#,
    );
    assert_eq!(answer, "[true,true,true]");
}

#[test]
fn canvas_pattern_host_video_pixels_are_copied_and_reset_with_resources() {
    let answer = canvas_host_probe(
        r#"(() => {
      const host=__canvasRestoreHost,results=[];
      for(const mutate of [v=>{v.src='next.webm'},v=>{v.setAttribute('src','next.webm')},v=>v.load(),v=>{v.srcObject=new MediaStream()}]){
        const video=document.createElement('video');video.src='first.webm';
        const accepted=host.setImageSourceState(video,'video'),bytes=new Uint8Array([9,8,7,255]);
        const stored=host.setImageSourcePixels(video,1,1,bytes);bytes[0]=100;
        const ctx=document.createElement('canvas').getContext('2d'),pattern=ctx.createPattern(video,'repeat');
        mutate(video);
        const stale=host.setImageSourcePixels(video,1,1,new Uint8Array([1,2,3,255]))===false;
        ctx.fillStyle=pattern;ctx.fillRect(0,0,1,1);
        const saved=JSON.parse(host.snapshotJSON(ctx))[0][2].__canvasPattern.rgba;
        const next=document.createElement('canvas').getContext('2d');next.fillStyle=next.createPattern(video,'repeat');next.fillRect(0,0,1,1);
        const empty=JSON.parse(host.snapshotJSON(next))[0][2].__canvasPattern.rgba;
        results.push([accepted,stored,stale,saved,empty]);
      }
      return results;
    })()"#,
    );
    let rows: serde_json::Value = serde_json::from_str(&answer).unwrap();
    assert_eq!(rows.as_array().unwrap().len(), 4);
    for row in rows.as_array().unwrap() {
        assert_eq!(
            row,
            &serde_json::json!([true, true, true, [9, 8, 7, 255], [0, 0, 0, 0]])
        );
    }
}

#[test]
fn canvas_pattern_host_video_rejects_spoofs_and_unknown_pixels() {
    let answer = canvas_host_probe(
        r#"(() => {
      const host=__canvasRestoreHost,video=document.createElement('video'),ctx=document.createElement('canvas').getContext('2d');
      const refused=[{},()=>{},Object.create(HTMLVideoElement.prototype),new Proxy(video,{}),document.createElement('audio'),document.createElementNS('http://www.w3.org/2000/svg','video')].map(v=>host.setImageSourceState(v,'video')!==true);
      host.setImageSourceState(video,'video');ctx.fillStyle=ctx.createPattern(video,'repeat');ctx.fillRect(0,0,1,1);
      let unknown=false;try{host.snapshotJSON(ctx)}catch(e){unknown=e.name==='NotSupportedError'}
      const other=document.createElement('video');other.src='first.webm';host.setImageSourceState(other,'video');host.setImageSourcePixels(other,1,1,new Uint8Array([3,4,5,255]));
      const ignored=other.readyState;const pixels=host.snapshotImageSource(other).rgba;
      return [refused,unknown,pixels,!('__nativeCanvasHostSetSourceState' in globalThis),!('resetCanvasVideoSource' in globalThis)];
    })()"#,
    );
    assert_eq!(
        answer,
        r#"[[true,true,true,true,true,true],true,[3,4,5,255],true,true]"#
    );
}

#[test]
fn canvas_pattern_host_video_origin_checks_survive_adoption() {
    with_page("<!doctype html><body></body>", |scope| {
        eval(scope, "globalThis.videoFrame=document.createElement('iframe');document.body.append(videoFrame)");
        let global = scope.get_current_context().global(scope);
        for (expr, alias) in [
            ("document", "__videoHost"),
            ("videoFrame.contentDocument", "__foreignVideoHost"),
        ] {
            let document = object(scope, expr);
            let record = get_interface_record(scope, document)
                .unwrap()
                .to_object(scope)
                .unwrap();
            let key = v8::String::new(scope, "canvasHost").unwrap();
            let host = record.get(scope, key.into()).unwrap();
            let key = v8::String::new(scope, alias).unwrap();
            global.set(scope, key.into(), host);
        }
        let actual = json(
            scope,
            r#"(() => {
          const host=__videoHost,foreign=videoFrame.contentDocument,video=document.createElement('video');
          host.setImageSourceState(video,'video');host.setImageSourcePixels(video,1,1,new Uint8Array([9,8,7,255]));
          const ctx=foreign.createElement('canvas').getContext('2d');
          const check=()=>{ctx.fillStyle=ctx.createPattern(video,'repeat');ctx.fillRect(0,0,1,1);try{__foreignVideoHost.snapshotJSON(ctx);return false}catch(e){return e.name==='NotSupportedError'}};
          const before=check();foreign.adoptNode(video);const after=check();
          const republish=host.setImageSourcePixels(video,1,1,new Uint8Array([1,2,3,255]))===false;
          return [before,after,republish];
        })()"#,
        );
        assert_eq!(actual, "[true,true,true]");
    });
}

#[test]
fn canvas_pattern_host_video_replays_chrome158_decoded_pixels() {
    use sha2::Digest;
    let control: serde_json::Value =
        serde_json::from_str(include_str!("canvas_video_source_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("canvas_video_source_probe.js"))
        ),
        control["probeSha256"]
    );
    let answer = canvas_host_probe(
        r#"(() => {
      const host=__canvasRestoreHost,video=document.createElement('video');host.setImageSourceState(video,'video');
      host.setImageSourcePixels(video,1,1,new Uint8Array([9,8,7,255]));
      const ctx=document.createElement('canvas').getContext('2d');ctx.fillStyle=ctx.createPattern(video,'repeat');ctx.fillRect(0,0,2,1);
      return host.snapshotJSON(ctx);
    })()"#,
    );
    let snapshot: String = serde_json::from_str(&answer).unwrap();
    let actual = turbo_dom_raster::canvas_ops_rgba(2, 1, &snapshot).unwrap();
    let expected: Vec<u8> = serde_json::from_value(control["result"].clone()).unwrap();
    assert_eq!(actual, expected);
}

#[test]
fn image_bitmap_bounded_pixels_and_lifecycle_match_chrome158() {
    use sha2::Digest;
    let probe = include_str!("image_bitmap_probe.js");
    let control: serde_json::Value =
        serde_json::from_str(include_str!("image_bitmap_chrome158.json")).unwrap();
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(probe.as_bytes())),
        control["probeSha256"]
    );
    with_page("<!doctype html><body></body>", |scope| {
        let document = object(scope, "document");
        let record = get_interface_record(scope, document)
            .unwrap()
            .to_object(scope)
            .unwrap();
        let key = v8::String::new(scope, "canvasHost").unwrap();
        let host = record.get(scope, key.into()).unwrap();
        let global = scope.get_current_context().global(scope);
        let key = v8::String::new(scope, "__canvasRestoreHost").unwrap();
        global.set(scope, key.into(), host);
        eval(scope,&format!("globalThis.__bitmapAnswer=null;({probe}).then(v=>globalThis.__bitmapAnswer=v,e=>globalThis.__bitmapAnswer=JSON.stringify(['error',e.name,e.message]));"));
        scope.perform_microtask_checkpoint();
        let actual: serde_json::Value =
            serde_json::from_str(&eval(scope, "__bitmapAnswer").to_rust_string_lossy(scope))
                .unwrap();
        assert_eq!(actual, control["result"]);
    });
}

#[test]
fn image_bitmap_private_sources_copies_and_close_keep_origin_gates() {
    with_page("<!doctype html><body></body>", |scope| {
        let document = object(scope, "document");
        let record = get_interface_record(scope, document)
            .unwrap()
            .to_object(scope)
            .unwrap();
        let key = v8::String::new(scope, "canvasHost").unwrap();
        let host = record.get(scope, key.into()).unwrap();
        let global = scope.get_current_context().global(scope);
        let key = v8::String::new(scope, "__canvasRestoreHost").unwrap();
        global.set(scope, key.into(), host);
        eval(
            scope,
            r#"globalThis.__bitmapAnswer=null;(async()=>{
          const host=__canvasRestoreHost,src=document.createElement('canvas');src.width=src.height=1;
          const s=src.getContext('2d');s.fillStyle='#ff0000';s.fillRect(0,0,1,1);
          const bitmap=await createImageBitmap(src);src.width=2;
          const copy=await createImageBitmap(bitmap),ctx=document.createElement('canvas').getContext('2d');
          const pattern=ctx.createPattern(bitmap,'repeat');bitmap.close();
          ctx.fillStyle=pattern;ctx.fillRect(0,0,1,1);const saved=host.snapshotJSON(ctx);
          let closed;try{await createImageBitmap(bitmap)}catch(e){closed=e.name}
          const frame=document.createElement('iframe');document.body.append(frame);
          const foreign=frame.contentDocument.createElement('canvas');foreign.width=foreign.height=1;foreign.getContext('2d').fillRect(0,0,1,1);
          let origin;try{await createImageBitmap(foreign)}catch(e){origin=e.name}
          const fresh=await frame.contentWindow.createImageBitmap(new ImageData(1,1));
          const crossSize=Object.getOwnPropertyDescriptor(ImageBitmap.prototype,'width').get.call(fresh);ImageBitmap.prototype.close.call(fresh);
          const unsupported=[];
          for(const [value,opts] of [[copy,{resizeWidth:2}],[copy,{resizeWidth:65,resizeQuality:'pixelated'}]]){
            try{await createImageBitmap(value,opts);unsupported.push('ok')}catch(e){unsupported.push(e.name)}
          }
          return JSON.stringify([host.snapshotImageSource(copy).rgba,saved,closed,origin,crossSize,fresh.width,unsupported]);
        })().then(v=>globalThis.__bitmapAnswer=v,e=>globalThis.__bitmapAnswer=JSON.stringify(['error',e.name,e.message]));"#,
        );
        scope.perform_microtask_checkpoint();
        let actual: serde_json::Value =
            serde_json::from_str(&eval(scope, "__bitmapAnswer").to_rust_string_lossy(scope))
                .unwrap();
        assert_eq!(actual[0], serde_json::json!([255, 0, 0, 255]));
        let pixels = turbo_dom_raster::canvas_ops_rgba(1, 1, actual[1].as_str().unwrap()).unwrap();
        assert_eq!(pixels, [255, 0, 0, 255]);
        assert_eq!(actual[2], "InvalidStateError");
        assert_eq!(actual[3], "NotSupportedError");
        assert_eq!(actual[4], 1);
        assert_eq!(actual[5], 0);
        assert_eq!(
            actual[6],
            serde_json::json!(["NotSupportedError", "NotSupportedError"])
        );
    });
}

#[test]
fn image_bitmap_pixelated_resize_matches_dense_chrome158_control() {
    use sha2::Digest;
    let probe = include_str!("image_bitmap_resize_probe.js");
    let control: serde_json::Value =
        serde_json::from_str(include_str!("image_bitmap_resize_chrome158.json")).unwrap();
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(probe.as_bytes())),
        control["probeSha256"]
    );
    with_page("<!doctype html><body></body>", |scope| {
        let document = object(scope, "document");
        let record = get_interface_record(scope, document)
            .unwrap()
            .to_object(scope)
            .unwrap();
        let key = v8::String::new(scope, "canvasHost").unwrap();
        let host = record.get(scope, key.into()).unwrap();
        let global = scope.get_current_context().global(scope);
        let key = v8::String::new(scope, "__canvasRestoreHost").unwrap();
        global.set(scope, key.into(), host);
        eval(scope,&format!("globalThis.__bitmapAnswer=null;({probe}).then(v=>globalThis.__bitmapAnswer=v,e=>globalThis.__bitmapAnswer=JSON.stringify(['error',e.name,e.message]));"));
        scope.perform_microtask_checkpoint();
        let actual: serde_json::Value =
            serde_json::from_str(&eval(scope, "__bitmapAnswer").to_rust_string_lossy(scope))
                .unwrap();
        assert_eq!(actual["examples"], control["result"]["examples"]);
        for (index, row) in actual["sweep"].as_array().unwrap().iter().enumerate() {
            assert_eq!(
                row,
                &control["result"]["sweep"][index],
                "source width {}",
                index + 1
            );
        }
        eval(
            scope,
            r#"(async()=>{
          const bytes=new Uint8ClampedArray([255,0,0,255,0,255,0,255,0,0,255,255,255,255,0,255,255,0,255,255,0,255,255,255]);
          const bitmap=await createImageBitmap(new ImageData(bytes,3,2),{resizeWidth:6,resizeHeight:4,resizeQuality:'pixelated'});
          const dest=document.createElement('canvas');dest.width=6;dest.height=4;const ctx=dest.getContext('2d');ctx.imageSmoothingEnabled=false;
          ctx.fillStyle=ctx.createPattern(bitmap,'repeat');bitmap.close();ctx.fillRect(0,0,6,4);return __canvasRestoreHost.snapshotJSON(ctx);
        })().then(v=>globalThis.__bitmapAnswer=v);"#,
        );
        scope.perform_microtask_checkpoint();
        let snapshot = eval(scope, "__bitmapAnswer").to_rust_string_lossy(scope);
        let pixels = turbo_dom_raster::canvas_ops_rgba(6, 4, &snapshot).unwrap();
        let expected: Vec<u8> =
            serde_json::from_value(control["result"]["examples"][0][3].clone()).unwrap();
        assert_eq!(pixels, expected);
    });
}

#[test]
fn image_bitmap_partial_alpha_patterns_match_chrome158_pixels() {
    use sha2::Digest;
    let probe = include_str!("image_bitmap_alpha_probe.js");
    let control: serde_json::Value =
        serde_json::from_str(include_str!("image_bitmap_alpha_chrome158.json")).unwrap();
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(probe.as_bytes())),
        control["probeSha256"]
    );
    with_page("<!doctype html><body></body>", |scope| {
        let document = object(scope, "document");
        let record = get_interface_record(scope, document)
            .unwrap()
            .to_object(scope)
            .unwrap();
        let key = v8::String::new(scope, "canvasHost").unwrap();
        let host = record.get(scope, key.into()).unwrap();
        let global = scope.get_current_context().global(scope);
        let key = v8::String::new(scope, "__canvasRestoreHost").unwrap();
        global.set(scope, key.into(), host);
        eval(scope,&format!("globalThis.__bitmapAnswer=null;({probe}).then(v=>globalThis.__bitmapAnswer=v,e=>globalThis.__bitmapAnswer=JSON.stringify(['error',e.name,e.message]));"));
        scope.perform_microtask_checkpoint();
        let rows: serde_json::Value =
            serde_json::from_str(&eval(scope, "__bitmapAnswer").to_rust_string_lossy(scope))
                .unwrap();
        assert_eq!(
            rows.as_array().unwrap().len(),
            control["result"].as_array().unwrap().len()
        );
        for (index, row) in rows.as_array().unwrap().iter().enumerate() {
            let width = row[1].as_u64().unwrap() as u32;
            let height = row.get(3).and_then(|v| v.as_u64()).unwrap_or(1) as u32;
            let pixels =
                turbo_dom_raster::canvas_ops_rgba(width, height, row[2].as_str().unwrap()).unwrap();
            let hash = pixels.iter().fold(2166136261u32, |hash, byte| {
                (hash ^ u32::from(*byte)).wrapping_mul(16777619)
            });
            assert_eq!(row[0], control["result"][index][0]);
            assert_eq!(row[1], control["result"][index][1]);
            assert_eq!(
                serde_json::json!(hash),
                control["result"][index][2],
                "alpha {}",
                row[0]
            );
        }
    });
}

#[test]
fn image_bitmap_alpha_source_keeps_unsupported_raster_ties_explicit() {
    with_page("<!doctype html><body></body>", |scope| {
        let document = object(scope, "document");
        let record = get_interface_record(scope, document)
            .unwrap()
            .to_object(scope)
            .unwrap();
        let key = v8::String::new(scope, "canvasHost").unwrap();
        let host = record.get(scope, key.into()).unwrap();
        let global = scope.get_current_context().global(scope);
        let key = v8::String::new(scope, "__canvasRestoreHost").unwrap();
        global.set(scope, key.into(), host);
        eval(
            scope,
            r#"(async()=>{
          const bitmap=await createImageBitmap(new ImageData(new Uint8ClampedArray([24,0,0,6]),1,1));
          const pixels=__canvasRestoreHost.snapshotImageSource(bitmap).rgba;
          const canvas=document.createElement('canvas');canvas.width=canvas.height=64;
          const ctx=canvas.getContext('2d');ctx.fillStyle=ctx.createPattern(bitmap,'repeat');ctx.fillRect(0,0,64,64);
          return JSON.stringify([pixels,__canvasRestoreHost.snapshotJSON(ctx)]);
        })().then(v=>globalThis.__bitmapAnswer=v);"#,
        );
        scope.perform_microtask_checkpoint();
        let actual: serde_json::Value =
            serde_json::from_str(&eval(scope, "__bitmapAnswer").to_rust_string_lossy(scope))
                .unwrap();
        assert_eq!(actual[0], serde_json::json!([24, 0, 0, 6]));
        assert!(
            turbo_dom_raster::canvas_ops_rgba(64, 64, actual[1].as_str().unwrap())
                .unwrap_err()
                .contains("readback half tie")
        );
    });
}

#[test]
fn offscreen_canvas_source_transfer_and_reset_match_chrome158() {
    use sha2::Digest;
    let probe = include_str!("offscreen_canvas_probe.js");
    let control: serde_json::Value =
        serde_json::from_str(include_str!("offscreen_canvas_chrome158.json")).unwrap();
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(probe.as_bytes())),
        control["probeSha256"]
    );
    let answer = canvas_host_probe(probe);
    let encoded: String = serde_json::from_str(&answer).unwrap();
    let mut actual: serde_json::Value = serde_json::from_str(&encoded).unwrap();
    for row in actual.as_array_mut().unwrap() {
        if row[0] == "retainedPattern" {
            let pixels = turbo_dom_raster::canvas_ops_rgba(4, 1, row[1].as_str().unwrap()).unwrap();
            row[1] = serde_json::json!(pixels);
        }
    }
    assert_eq!(actual, control["result"]);
}

#[test]
fn offscreen_canvas_transfer_is_private_atomic_and_fail_closed() {
    let answer = canvas_host_probe(
        r#"(()=>{
      const host=__canvasRestoreHost,s=new OffscreenCanvas(1,1),ctx=s.getContext('2d');ctx.fillStyle='#ff0000';ctx.fillRect(0,0,1,1);
      Object.freeze(ctx._ops);let locked;try{s.transferToImageBitmap()}catch(e){locked=e.name}
      const kept=host.snapshotImageSource(s).rgba;
      const unknown=new OffscreenCanvas(1,1),u=unknown.getContext('2d');u.fillRect(.5,0,1,1);const before=u._ops.length;let unproved;try{unknown.transferToImageBitmap()}catch(e){unproved=e.name}
      const refused=[];for(const value of [{},Object.create(OffscreenCanvas.prototype),new Proxy(s,{})]){try{OffscreenCanvas.prototype.getContext.call(value,'2d');refused.push(false)}catch(e){refused.push(e.name==='TypeError')}}
      const safe=new OffscreenCanvas(1,1),c=safe.getContext('2d');c.fillRect(0,0,1,1);const old=Object.getOwnPropertyDescriptor(Array.prototype,'0');let calls=0,bitmap;
      try{Object.defineProperty(Array.prototype,'0',{set(){calls++;throw Error('guest')},configurable:true});bitmap=safe.transferToImageBitmap();}
      finally{if(old)Object.defineProperty(Array.prototype,'0',old);else delete Array.prototype[0]}
      let settings;try{new OffscreenCanvas(1,1).getContext('2d',{alpha:false})}catch(e){settings=e.name}
      // Readback now succeeds (turbo-dom#673): the context's own getImageData returns the
      // backing's straight-alpha pixels. A transfer-then-readback is still host-governed.
      const readback=Array.from(c.getImageData(0,0,1,1).data);
      return [locked,kept,unproved,before===u._ops.length,refused,calls,host.snapshotImageSource(bitmap).rgba,host.snapshotImageSource(safe).rgba,settings,readback];
    })()"#,
    );
    assert_eq!(
        answer,
        r#"["NotSupportedError",[255,0,0,255],"NotSupportedError",true,[true,true,true],0,[0,0,0,255],[0,0,0,0],"NotSupportedError",[0,0,0,0]]"#
    );
}

/// OffscreenCanvas public pixel readback (turbo-dom#673): getImageData,
/// transferToImageBitmap round-trip and convertToBlob('image/png') decoded
/// pixels match Chrome 158. The PNG byte stream differs byte-wise (this
/// binding ships uncompressed zlib stored blocks), so convertToBlob rows are
/// compared post-decode via `turbo_dom_layout::image::PngFrame`.
#[test]
fn offscreen_canvas_readback_matches_chrome158() {
    use sha2::Digest;
    use turbo_dom_layout::image::{PngBudget, PngFrame};
    let probe = include_str!("offscreen_canvas_readback_probe.js");
    let control: serde_json::Value =
        serde_json::from_str(include_str!("offscreen_canvas_readback_chrome158.json")).unwrap();
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(probe.as_bytes())),
        control["probeSha256"]
    );
    let actual = canvas_async_probe(probe);
    let actual: Vec<serde_json::Value> = serde_json::from_str(&actual).unwrap();
    let expected = control["result"].as_array().unwrap();
    assert_eq!(actual.len(), expected.len(), "row count: {actual:#?}");
    let decode = |bytes: &[u8]| -> Option<(u32, u32, Vec<u8>)> {
        let frame = PngFrame::decode(bytes, PngBudget::PngDefault)?;
        Some((frame.width, frame.height, frame.samples))
    };
    for (a, e) in actual.iter().zip(expected.iter()) {
        let a = a.as_array().unwrap();
        let e = e.as_array().unwrap();
        let name = a[0].as_str().unwrap();
        assert_eq!(a[0], e[0], "row name mismatch");
        if name == "convertToBlobPng" {
            // Chrome: [name, blob.type, [bytes...]]. Decode and compare pixels.
            assert_eq!(a[1], e[1], "convertToBlobPng blob type");
            let a_bytes: Vec<u8> = a[2]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| u8::try_from(v.as_u64().unwrap()).unwrap())
                .collect();
            let e_bytes: Vec<u8> = e[2]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| u8::try_from(v.as_u64().unwrap()).unwrap())
                .collect();
            let decoded_a = decode(&a_bytes).expect("binding PNG decodes");
            let decoded_e = decode(&e_bytes).expect("Chrome PNG decodes");
            assert_eq!(
                decoded_a, decoded_e,
                "convertToBlobPng decoded pixels differ"
            );
        } else {
            assert_eq!(a, e, "row {name}");
        }
    }
}

/// Run a canvas host probe whose top-level `(async () => …)()` returns a
/// `Promise<string>`, drain microtasks until it settles, then return the JSON
/// result. convertToBlob's Promise chain is microtask-only, so no event loop
/// is wired up beyond the default checkpoint.
fn canvas_async_probe(code: &str) -> String {
    let mut answer = String::new();
    with_page("<!doctype html><body></body>", |scope| {
        set_dom_conformance(scope, DomConformance::default());
        assert!(crate::browser_env::install_blob_file_form_data_host(scope));
        let document = object(scope, "document");
        let record = get_interface_record(scope, document)
            .unwrap()
            .to_object(scope)
            .unwrap();
        let key = v8::String::new(scope, "canvasHost").unwrap();
        let host = record.get(scope, key.into()).unwrap();
        let global = scope.get_current_context().global(scope);
        let key = v8::String::new(scope, "__canvasRestoreHost").unwrap();
        global.set(scope, key.into(), host);
        v8::tc_scope!(let scope, scope);
        let source = v8::String::new(scope, code).unwrap();
        let promise_value = v8::Script::compile(scope, source, None)
            .and_then(|script| script.run(scope))
            .unwrap_or_else(|| {
                let message = scope
                    .exception()
                    .map(|exception| exception.to_rust_string_lossy(scope))
                    .unwrap_or_else(|| "<no exception>".to_string());
                panic!("probe compile/run: {message}");
            });
        let promise = v8::Local::<v8::Promise>::try_from(promise_value)
            .expect("probe returns a Promise");
        for _ in 0..1000 {
            scope.perform_microtask_checkpoint();
            if promise.state() != v8::PromiseState::Pending {
                break;
            }
        }
        scope.perform_microtask_checkpoint();
        assert_eq!(
            promise.state(),
            v8::PromiseState::Fulfilled,
            "probe did not settle: {}",
            promise.result(scope).to_rust_string_lossy(scope)
        );
        answer = promise.result(scope).to_rust_string_lossy(scope);
    });
    answer
}

#[test]
fn offscreen_canvas_foreign_pixels_keep_verified_origin_gates() {
    with_page("<!doctype html><body></body>", |scope| {
        eval(scope,"globalThis.offscreenFrame=document.createElement('iframe');document.body.append(offscreenFrame)");
        let global = scope.get_current_context().global(scope);
        let top = scope.get_current_context();
        let child_doc = object(scope, "offscreenFrame.contentDocument");
        let child = child_doc.get_creation_context(scope).unwrap();
        for (expr, alias) in [
            ("document", "__offscreenTop"),
            ("offscreenFrame.contentDocument", "__offscreenForeign"),
        ] {
            let document = object(scope, expr);
            let record = get_interface_record(scope, document)
                .unwrap()
                .to_object(scope)
                .unwrap();
            let key = v8::String::new(scope, "canvasHost").unwrap();
            let host = record.get(scope, key.into()).unwrap();
            let key = v8::String::new(scope, alias).unwrap();
            global.set(scope, key.into(), host);
        }
        let answer = json(
            scope,
            r#"(()=>{
          const source=new offscreenFrame.contentWindow.OffscreenCanvas(1,1);const ctx=OffscreenCanvas.prototype.getContext.call(source,'2d');ctx.fillStyle='#ff0000';ctx.fillRect(0,0,1,1);
          const bitmap=OffscreenCanvas.prototype.transferToImageBitmap.call(source);globalThis.offscreenSavedBitmap=bitmap;
          const target=document.createElement('canvas').getContext('2d');target.fillStyle=target.createPattern(bitmap,'repeat');target.fillRect(0,0,1,1);
          let blocked=false;try{__offscreenTop.snapshotJSON(target)}catch(e){blocked=e.name==='NotSupportedError'}
          return [blocked,bitmap instanceof offscreenFrame.contentWindow.ImageBitmap,ctx.canvas===source];
        })()"#,
        );
        assert_eq!(answer, "[true,true,true]");
        let token = v8::String::new(scope, "https://same.example").unwrap();
        top.set_security_token(token.into());
        child.set_security_token(token.into());
        eval(scope,"__offscreenTop.setDocumentOrigin('https://same.example');__offscreenForeign.setDocumentOrigin('https://same.example')");
        let actual = json(
            scope,
            r#"(()=>{
          const ctx=document.createElement('canvas').getContext('2d');ctx.fillStyle=ctx.createPattern(offscreenSavedBitmap,'repeat');ctx.fillRect(0,0,1,1);
          return JSON.parse(__offscreenTop.snapshotJSON(ctx))[0][2].__canvasPattern.rgba;
        })()"#,
        );
        assert_eq!(actual, "[255,0,0,255]");
    });
}

#[test]
fn video_frame_rgba_source_copy_close_and_pattern_match_chrome158() {
    use sha2::Digest;
    let probe = include_str!("video_frame_probe.js");
    let control: serde_json::Value =
        serde_json::from_str(include_str!("video_frame_chrome158.json")).unwrap();
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(probe.as_bytes())),
        control["probeSha256"]
    );
    with_page("<!doctype html><body></body>", |scope| {
        let document = object(scope, "document");
        let record = get_interface_record(scope, document)
            .unwrap()
            .to_object(scope)
            .unwrap();
        let key = v8::String::new(scope, "canvasHost").unwrap();
        let host = record.get(scope, key.into()).unwrap();
        let global = scope.get_current_context().global(scope);
        let key = v8::String::new(scope, "__canvasRestoreHost").unwrap();
        global.set(scope, key.into(), host);
        eval(scope,&format!("globalThis.__frameAnswer=null;({probe}).then(v=>globalThis.__frameAnswer=v,e=>globalThis.__frameAnswer=JSON.stringify(['error',e.name,e.message]));"));
        scope.perform_microtask_checkpoint();
        let mut actual: serde_json::Value =
            serde_json::from_str(&eval(scope, "__frameAnswer").to_rust_string_lossy(scope))
                .unwrap();
        if let Some(rows) = actual.as_array_mut() {
            for row in rows {
                if row[0] == "pattern" || row[0] == "alphaPattern" {
                    let width = if row[0] == "pattern" { 4 } else { 2 };
                    let pixels =
                        turbo_dom_raster::canvas_ops_rgba(width, 1, row[1].as_str().unwrap())
                            .unwrap();
                    row[1] = serde_json::json!(pixels);
                }
            }
        }
        assert_eq!(actual, control["result"]);
    });
}

#[test]
fn video_frame_buffer_offsets_private_metadata_and_invalidations_are_safe() {
    with_page("<!doctype html><body></body>", |scope| {
        eval(
            scope,
            r#"globalThis.__frameAnswer=null;(async()=>{
          const bytes=new Uint8Array(16);bytes.set([255,0,0,255,0,255,0,255],4);
          const frame=new VideoFrame(new DataView(bytes.buffer,4,8),{format:'RGBA',codedWidth:2,codedHeight:1,timestamp:8});bytes.fill(0);
          Object.defineProperty(frame,'codedWidth',{value:99999});const size=frame.allocationSize();
          const output=new Uint8Array(12);output.fill(99);await frame.copyTo(new DataView(output.buffer,2,8),{format:'BGRA'});
          const clone=frame.clone();frame.close();const copied=new Uint8Array(8);await clone.copyTo(copied);
          const rejects=[];const getter=Object.getOwnPropertyDescriptor(VideoFrame.prototype,'codedWidth').get;
          for(const value of [{},Object.create(VideoFrame.prototype),new Proxy(clone,{})]){try{getter.call(value);rejects.push(false)}catch(e){rejects.push(e.name==='TypeError')}}
          let colorSpoof,rectSpoof;try{Object.getOwnPropertyDescriptor(VideoColorSpace.prototype,'primaries').get.call(Object.create(VideoColorSpace.prototype))}catch(e){colorSpoof=e.name}
          try{Object.getOwnPropertyDescriptor(DOMRectReadOnly.prototype,'width').get.call(Object.create(DOMRectReadOnly.prototype))}catch(e){rectSpoof=e.name}
          const target=new Uint8Array(8);let reentry;try{await clone.copyTo(target,{get format(){clone.close();return 'RGBA'}})}catch(e){reentry=e.name}
          const unsupported=[];
          for(const make of [()=>new VideoFrame(new Uint8Array(4),{format:'I420',codedWidth:1,codedHeight:1,timestamp:0}),()=>new VideoFrame(new Uint8Array(4),{format:'RGBA',codedWidth:1,codedHeight:1,timestamp:0,visibleRect:{x:0,y:0,width:1,height:1}}),()=>{const s=new OffscreenCanvas(1,1);s.getContext('2d').fillRect(.5,0,1,1);return new VideoFrame(s,{timestamp:0})}]){try{make();unsupported.push('ok')}catch(e){unsupported.push(e.name)}}
          const canvas=document.createElement('canvas');canvas.width=canvas.height=64;canvas.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray([255,0,0,128]),1,1),0,0);
          try{new VideoFrame(canvas,{timestamp:0});unsupported.push('ok')}catch(e){unsupported.push(e.name)}
          return JSON.stringify([size,Array.from(output),Array.from(copied),rejects,colorSpoof,rectSpoof,reentry,Array.from(target),unsupported]);
        })().then(v=>globalThis.__frameAnswer=v,e=>globalThis.__frameAnswer=JSON.stringify(['error',e.name,e.message]));"#,
        );
        scope.perform_microtask_checkpoint();
        let actual: serde_json::Value =
            serde_json::from_str(&eval(scope, "__frameAnswer").to_rust_string_lossy(scope))
                .unwrap();
        assert_eq!(
            actual,
            serde_json::json!([
                8,
                [99, 99, 0, 0, 255, 255, 0, 255, 0, 255, 99, 99],
                [255, 0, 0, 255, 0, 255, 0, 255],
                [true, true, true],
                "TypeError",
                "TypeError",
                "InvalidStateError",
                [0, 0, 0, 0, 0, 0, 0, 0],
                [
                    "NotSupportedError",
                    "NotSupportedError",
                    "NotSupportedError",
                    "NotSupportedError"
                ]
            ])
        );
    });
}

#[test]
fn video_frame_canvas_sources_require_verified_cross_document_origins() {
    with_page("<!doctype html><body></body>", |scope| {
        eval(scope,"globalThis.frameOwner=document.createElement('iframe');document.body.append(frameOwner)");
        let global = scope.get_current_context().global(scope);
        let top = scope.get_current_context();
        let child_doc = object(scope, "frameOwner.contentDocument");
        let child = child_doc.get_creation_context(scope).unwrap();
        for (expr, alias) in [
            ("document", "__frameTopHost"),
            ("frameOwner.contentDocument", "__frameChildHost"),
        ] {
            let document = object(scope, expr);
            let record = get_interface_record(scope, document)
                .unwrap()
                .to_object(scope)
                .unwrap();
            let key = v8::String::new(scope, "canvasHost").unwrap();
            let host = record.get(scope, key.into()).unwrap();
            let key = v8::String::new(scope, alias).unwrap();
            global.set(scope, key.into(), host);
        }
        let before = json(
            scope,
            r#"(()=>{
          const source=frameOwner.contentDocument.createElement('canvas');source.width=source.height=1;source.getContext('2d').fillStyle='#ff0000';source.getContext('2d').fillRect(0,0,1,1);globalThis.foreignFrameCanvas=source;
          const offscreen=new frameOwner.contentWindow.OffscreenCanvas(1,1);const c=offscreen.getContext('2d');c.fillStyle='#00ff00';c.fillRect(0,0,1,1);globalThis.foreignFrameOffscreen=offscreen;
          const errors=[];for(const image of [source,offscreen]){try{new VideoFrame(image,{timestamp:0});errors.push('ok')}catch(e){errors.push(e.name)}}return errors;
        })()"#,
        );
        assert_eq!(before, r#"["NotSupportedError","NotSupportedError"]"#);
        let token = v8::String::new(scope, "https://same.example").unwrap();
        top.set_security_token(token.into());
        child.set_security_token(token.into());
        eval(scope,"__frameTopHost.setDocumentOrigin('https://same.example');__frameChildHost.setDocumentOrigin('https://same.example')");
        let after = json(
            scope,
            r#"(()=>{
          const frame=new VideoFrame(foreignFrameCanvas,{timestamp:2});foreignFrameCanvas.width=2;
          const canvas=document.createElement('canvas').getContext('2d');canvas.fillStyle=canvas.createPattern(frame,'repeat');frame.close();canvas.fillRect(0,0,1,1);
          const red=JSON.parse(__frameTopHost.snapshotJSON(canvas))[0][2].__canvasPattern.rgba;
          const offscreenFrame=new VideoFrame(foreignFrameOffscreen,{timestamp:3});foreignFrameOffscreen.width=2;const other=document.createElement('canvas').getContext('2d');other.fillStyle=other.createPattern(offscreenFrame,'repeat');offscreenFrame.close();other.fillRect(0,0,1,1);
          return [red,JSON.parse(__frameTopHost.snapshotJSON(other))[0][2].__canvasPattern.rgba];
        })()"#,
        );
        assert_eq!(after, "[[255,0,0,255],[0,255,0,255]]");
    });
}

#[test]
fn video_frame_offscreen_source_histories_match_chrome158() {
    use sha2::Digest;
    let probe = include_str!("video_frame_offscreen_probe.js");
    let control: serde_json::Value =
        serde_json::from_str(include_str!("video_frame_offscreen_chrome158.json")).unwrap();
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(probe.as_bytes())),
        control["probeSha256"]
    );
    with_page("<!doctype html><body></body>", |scope| {
        eval(scope,&format!("globalThis.__frameAnswer=null;({probe}).then(v=>globalThis.__frameAnswer=v,e=>globalThis.__frameAnswer=JSON.stringify(['error',e.name,e.message]));"));
        scope.perform_microtask_checkpoint();
        let actual: serde_json::Value =
            serde_json::from_str(&eval(scope, "__frameAnswer").to_rust_string_lossy(scope))
                .unwrap();
        assert_eq!(actual, control["result"]);
    });
}

#[test]
fn video_frame_small_image_alpha_planes_and_patterns_match_chrome158() {
    use sha2::Digest;
    let probe = include_str!("video_frame_alpha_probe.js");
    let control: serde_json::Value =
        serde_json::from_str(include_str!("video_frame_alpha_chrome158.json")).unwrap();
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(probe.as_bytes())),
        control["probeSha256"]
    );
    with_page("<!doctype html><body></body>", |scope| {
        let document = object(scope, "document");
        let record = get_interface_record(scope, document)
            .unwrap()
            .to_object(scope)
            .unwrap();
        let key = v8::String::new(scope, "canvasHost").unwrap();
        let host = record.get(scope, key.into()).unwrap();
        let global = scope.get_current_context().global(scope);
        let key = v8::String::new(scope, "__canvasRestoreHost").unwrap();
        global.set(scope, key.into(), host);
        eval(scope,&format!("globalThis.__frameAnswer=null;({probe}).then(v=>globalThis.__frameAnswer=v,e=>globalThis.__frameAnswer=JSON.stringify(['error',e.name,e.message]));"));
        scope.perform_microtask_checkpoint();
        let rows: serde_json::Value =
            serde_json::from_str(&eval(scope, "__frameAnswer").to_rust_string_lossy(scope))
                .unwrap();
        assert_eq!(rows.as_array().unwrap().len(), 1295);
        for (index, row) in rows.as_array().unwrap().iter().enumerate() {
            let width = row.get(6).and_then(|v| v.as_u64()).unwrap_or(256) as u32;
            let height = row.get(7).and_then(|v| v.as_u64()).unwrap_or(1) as u32;
            let pixels =
                turbo_dom_raster::canvas_ops_rgba(width, height, row[5].as_str().unwrap()).unwrap();
            let hash = pixels.iter().fold(2166136261u32, |hash, byte| {
                (hash ^ u32::from(*byte)).wrapping_mul(16777619)
            });
            let mut actual = row.clone();
            actual[5] = serde_json::json!(hash);
            assert_eq!(
                actual, control["result"][index],
                "kind {}, alpha {}",
                row[0], row[1]
            );
        }
    });
}

#[test]
fn video_frame_plane_generations_and_unproved_large_conversion_fail_closed() {
    with_page("<!doctype html><body></body>", |scope| {
        let document = object(scope, "document");
        let record = get_interface_record(scope, document)
            .unwrap()
            .to_object(scope)
            .unwrap();
        let key = v8::String::new(scope, "canvasHost").unwrap();
        let host = record.get(scope, key.into()).unwrap();
        let global = scope.get_current_context().global(scope);
        let key = v8::String::new(scope, "__canvasRestoreHost").unwrap();
        global.set(scope, key.into(), host);
        eval(
            scope,
            r#"globalThis.__frameAnswer=null;(async()=>{
          const host=__canvasRestoreHost,frame=new VideoFrame(new Uint8Array([255,0,0,255]),{format:'RGBA',codedWidth:1,codedHeight:1,timestamp:0}),ctx=document.createElement('canvas').getContext('2d');ctx.fillStyle=ctx.createPattern(frame,'repeat');
          host.setImageSourceState(frame,'video-frame');const errors=[],dest=new Uint8Array(4);dest.fill(77);
          try{await frame.copyTo(dest)}catch(e){errors.push(e.name)}
          try{frame.clone()}catch(e){errors.push(e.name)}
          host.setImageSourcePixels(frame,1,1,new Uint8Array([0,0,255,255]));try{await frame.copyTo(dest)}catch(e){errors.push(e.name)}
          try{new VideoFrame(frame)}catch(e){errors.push(e.name)}frame.close();ctx.fillRect(0,0,1,1);
          const bytes=new Uint8Array(64*64*4);bytes.set([137,31,213,127]);const large=new VideoFrame(bytes,{format:'RGBA',codedWidth:64,codedHeight:64,timestamp:0}),same=new Uint8Array(bytes.length),cross=new Uint8Array(bytes.length);cross.fill(77);await large.copyTo(same);
          let unsupported;try{await large.copyTo(cross,{format:'BGRA'})}catch(e){unsupported=e.name}large.close();
          return JSON.stringify([errors,Array.from(dest),host.snapshotJSON(ctx),Array.from(same.slice(0,4)),unsupported,cross.every(v=>v===77)]);
        })().then(v=>globalThis.__frameAnswer=v,e=>globalThis.__frameAnswer=JSON.stringify(['error',e.name,e.message]));"#,
        );
        scope.perform_microtask_checkpoint();
        let actual: serde_json::Value =
            serde_json::from_str(&eval(scope, "__frameAnswer").to_rust_string_lossy(scope))
                .unwrap();
        assert_eq!(
            actual[0],
            serde_json::json!([
                "NotSupportedError",
                "NotSupportedError",
                "NotSupportedError",
                "NotSupportedError"
            ])
        );
        assert_eq!(actual[1], serde_json::json!([77, 77, 77, 77]));
        assert_eq!(
            turbo_dom_raster::canvas_ops_rgba(1, 1, actual[2].as_str().unwrap()).unwrap(),
            [255, 0, 0, 255]
        );
        assert_eq!(actual[3], serde_json::json!([137, 31, 213, 127]));
        assert_eq!(actual[4], "NotSupportedError");
        assert_eq!(actual[5], true);
    });
}

/// Refused embedder input must not replace the live page or poison a later install.
#[test]
fn coverage_xml_window_rejection_preserves_page_and_allows_retry() {
    with_page("<!doctype html><p id=original>kept</p>", |scope| {
        let original = object(scope, "document");
        for (mime, encoding, expected) in [
            ("text/html", "utf-8", "unsupported XML MIME type"),
            (
                "application/xml",
                "not-a-real-codec",
                "unsupported XML encoding",
            ),
        ] {
            let error = install_independent_xml(scope, "<r/>", mime, encoding).unwrap_err();
            assert_eq!(error.to_string(), expected);
            let current = object(scope, "document");
            assert!(current.strict_equals(original.into()));
            assert_eq!(
                json(scope, "document.getElementById('original').textContent"),
                r#""kept""#
            );
        }
        assert!(crate::browser_env::install_independent_xml_checked(
            scope,
            "<?task kept?><r/>",
            "application/xml",
            "utf-8"
        )
        .unwrap());
        assert_eq!(json(scope, "[document.contentType,document.characterSet,document.firstChild.target,document.firstChild.data,document.documentElement.nodeName]"),
            r#"["application/xml","UTF-8","task","kept","r"]"#);
    });
}

/// Host import copies a genuine XML PI without moving it or evaluating markup.
#[test]
fn coverage_host_import_preserves_pi_and_rejects_non_document_destination() {
    with_page("<!doctype html><p id=unchanged>kept</p>", |scope| {
        let destination = object(scope, "document");
        let element = object(scope, "document.getElementById('unchanged')");
        let source: Vec<u16> = "<r><?work a &amp; b?></r>".encode_utf16().collect();
        let parsed = parse_xml_document_units(scope, &source, "application/xml");
        let global = scope.get_current_context().global(scope);
        let key = v8::String::new(scope, "sourceDocument").unwrap();
        global.set(scope, key.into(), parsed.document.into());
        let pi = object(scope, "sourceDocument.documentElement.firstChild");
        assert_eq!(
            import_document_node(scope, element, pi, true).unwrap_err(),
            "Illegal invocation"
        );
        assert_eq!(
            json(scope, "document.getElementById('unchanged').innerHTML"),
            r#""kept""#
        );
        let clone = import_document_node(scope, destination, pi, true).unwrap();
        assert!(!clone.strict_equals(pi.into()));
        let key = v8::String::new(scope, "importedPI").unwrap();
        global.set(scope, key.into(), clone.into());
        assert_eq!(json(scope, "[importedPI.nodeType,importedPI.target,importedPI.data,importedPI.ownerDocument===document,importedPI.parentNode===null,sourceDocument.documentElement.firstChild===sourceDocument.documentElement.lastChild]"),
            r#"[7,"work","a &amp; b",true,true,true]"#);
    });
}

/// A checked host dispatch consumes a fresh event once and reports listener errors.
#[test]
fn coverage_checked_host_node_dispatch_reports_throw_and_rejects_reuse() {
    with_page("<!doctype html><button id=b>go</button>", |scope| {
        eval(scope, "globalThis.seen=[];globalThis.problem=new Error('listener failure');window.addEventListener('error',e=>{seen.push(['error',e.error===problem,e.isTrusted]);e.preventDefault()});document.getElementById('b').addEventListener('work',e=>{seen.push(['first',e.isTrusted]);throw problem});document.getElementById('b').addEventListener('work',e=>seen.push(['last',e.isTrusted]));");
        let target = object(scope, "document.getElementById('b')");
        let event = object(scope, "new Event('work')");
        assert_eq!(
            dispatch_host_event_checked(scope, event, target),
            Some(true)
        );
        assert_eq!(
            json(scope, "seen"),
            r#"[["first",true],["error",true,true],["last",true]]"#
        );
        assert_eq!(dispatch_host_event_checked(scope, event, target), None);
        let fresh = object(scope, "new Event('unused')");
        let plain = v8::Object::new(scope);
        assert_eq!(dispatch_host_event_checked(scope, fresh, plain), None);
        assert_eq!(json(scope, "seen.length"), "3");
    });
}

/// A caught host callback error reaches the Window error channel with its identity.
#[test]
fn coverage_report_host_exception_preserves_error_identity() {
    with_page("<!doctype html>", |scope| {
        eval(scope, "globalThis.seen=[];globalThis.problem=new TypeError('host failure');window.addEventListener('error',e=>{seen.push([e.error===problem,e.isTrusted,e.cancelable]);e.preventDefault()})");
        let error = eval(scope, "problem");
        report_host_exception(scope, error);
        assert_eq!(json(scope, "seen"), "[[true,true,true]]");
        assert_eq!(json(scope, "problem.message"), r#""host failure""#);
    });
}

#[cfg(feature = "host-internals")]
#[test]
fn passive_css_effect_index_requires_host_checkpoints_and_live_window_elements() {
    use crate::host_internals as host;
    with_page("<!doctype html><div id=d></div>", |scope| {
        let element = object(scope, "document.getElementById('d')");
        scope.set_microtasks_policy(v8::MicrotasksPolicy::Auto);
        assert_eq!(host::css_effect_index_empty(scope, element), None);
        scope.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
        assert_eq!(host::css_effect_index_empty(scope, element), Some(true));
        let document = object(scope, "document");
        assert_eq!(host::css_effect_index_empty(scope, document), None);
        let inert = object(scope, "document.implementation.createHTMLDocument('').body");
        assert_eq!(host::css_effect_index_empty(scope, inert), None);
        assert_eq!(host::css_effect_index_empty(scope, element), Some(true));
    });
}

#[test]
fn canvas_capture_methods_match_chrome158() {
    use sha2::Digest;
    let probe = include_str!("canvas_capture_probe.js");
    let oracle: serde_json::Value =
        serde_json::from_str(include_str!("canvas_capture_chrome158.json")).unwrap();
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(probe.as_bytes())),
        oracle["probeSha256"]
    );
    let answer = canvas_host_probe(probe);
    let actual: serde_json::Value = serde_json::from_str(&answer).unwrap();
    assert_eq!(actual, oracle["result"]);
}

#[test]
fn canvas_capture_placeholder_and_frames_match_chrome158_after_paint() {
    let oracle: serde_json::Value =
        serde_json::from_str(include_str!("canvas_capture_chrome158.json")).unwrap();
    let answer = canvas_host_probe(
        r#"(() => {
      const host=__canvasRestoreHost;
      const canvas=document.createElement('canvas');
      canvas.width=canvas.height=8;
      document.body.append(canvas);
      const original=canvas.transferControlToOffscreen();
      const error=f=>{try{f();return null;}catch(e){return [e.name,e.message]}};
      const noTransfer=error(()=>host.cloneOffscreen(original));
      for(const list of [[],[{}],[original,original]])if(error(()=>host.cloneOffscreen(original,list))[0]!=='DataCloneError')throw Error('missing transfer guard');
      const off=host.cloneOffscreen(original,[original]);
      const detach=[original.width,original.height,off.width,off.height,error(()=>original.getContext('2d')),error(()=>{original.width=20}),error(()=>host.cloneOffscreen(original,[original]))];
      const ctx=off.getContext('2d'),busy=error(()=>host.cloneOffscreen(off,[off]));
      const settings=canvas.captureStream().getTracks()[0].getSettings();delete settings.deviceId;
      const stream=canvas.captureStream(0),track=stream.getTracks()[0];
      const read=f=>Array.from(host.snapshotImageSource(f).rgba).slice(0,4);
      const draw=(color,t)=>{
        track.requestFrame();
        ctx.fillStyle=color;ctx.fillRect(0,0,8,8);
        const frame=host.takeCanvasFrame(track,t);
        if (!(frame instanceof VideoFrame)||frame.timestamp!==t)throw Error('missing frame');
        return [read(canvas),read(frame)];
      };
      const red=draw('#ff0000',100), retained=host.snapshotImageSource(canvas);
      const blue=draw('#0000ff',200);
      const ops=host.snapshotJSON(host.readContext(canvas));
      track.enabled=false;
      const disabled=draw('#ff0000',300);
      track.enabled=true;
      off.width=4;
      const resized=[canvas.width,canvas.getAttribute('width'),host.size(canvas)[0],read(canvas)];
      const img=new Image();
      __canvasImageHost.setState(img,{complete:true,naturalWidth:2,naturalHeight:1,currentSrc:'https://other.example/pixel.png'});
      host.setOriginClean(img,false);
      const c=document.createElement('canvas');
      c.getContext('2d').drawImage(img,0,0);
      const taint=error(()=>c.captureStream());
      return {noTransfer,detach,busy,settings,red,blue,disabled,ops,resized,taint,retained:Array.from(retained.rgba).slice(0,4)};
    })()"#,
    );
    let actual: serde_json::Value = serde_json::from_str(&answer).unwrap();
    for key in [
        "noTransfer",
        "detach",
        "busy",
        "settings",
        "red",
        "blue",
        "disabled",
        "taint",
    ] {
        assert_eq!(actual[key], oracle["facts"][key], "{key}");
    }
    assert_eq!(actual["retained"], oracle["facts"]["red"][0]);
    assert_eq!(
        actual["resized"],
        serde_json::json!([4, "4", 4, [0, 0, 0, 0]])
    );
    let replay = turbo_dom_raster::canvas_ops_rgba(8, 8, actual["ops"].as_str().unwrap()).unwrap();
    assert_eq!(replay, [0, 0, 255, 255].repeat(64));
}

#[test]
fn canvas_capture_render_ticks_stop_taint_and_retention() {
    let answer = canvas_host_probe(
        r#"(() => {
      const host=__canvasRestoreHost,c=document.createElement('canvas');
      c.width=c.height=1;
      document.body.append(c);
      const ctx=c.getContext('2d'), stream=c.captureStream(10), t=stream.getTracks()[0];
      const manual=c.captureStream(0).getTracks()[0];
      const frame=(track,ts)=>host.takeCanvasFrame(track,ts);
      const bytes=source=>Array.from(host.snapshotImageSource(source).rgba);
      const paint=n=>ctx.putImageData(new ImageData(new Uint8ClampedArray([n,0,0,255]),1),0,0);
      const error=f=>{try{f();return null}catch(e){return e.name}};
      ctx.getImageData(0,0,1,1);
      const out=[frame(t,0),error(()=>frame(t,NaN)),error(()=>frame(t,-1))];
      paint(1);
      const first=frame(t,0);
      out.push(bytes(frame(manual,0)),frame(t,100000));
      paint(2);
      out.push(frame(t,99999),bytes(frame(t,100000)),frame(manual,500000));
      manual.requestFrame();manual.requestFrame();
      out.push(bytes(frame(manual,500001)));
      paint(3);
      out.push(frame(manual,700000));
      t.enabled=false;out.push(bytes(frame(t,700000)));t.enabled=true;paint(3);
      c.remove();
      out.push(bytes(frame(t,800001)),bytes(first),t.readyState);
      host.setOriginClean(c,false);
      const target=document.createElement('canvas').getContext('2d');
      target.fillStyle=target.createPattern(c,'repeat');target.fillRect(0,0,1,1);
      if(host.snapshotImageSource(target.canvas))throw Error('tainted pattern exposed');
      out.push(frame(t,900000),t.muted,host.snapshotPatternSource(c),host.snapshotImageSource(c));
      c.width=1;paint(4);out.push(bytes(frame(t,900001)),t.muted);
      c.width=0;out.push(frame(t,1000001));
      c.width=2;c.height=0;out.push(frame(t,1000002));
      c.height=1;paint(5);out.push(frame(t,1000003).codedWidth,t.getSettings().width);
      t.stop();paint(6);t.requestFrame();out.push(frame(t,2000000),t.readyState,stream.active);
      const large=document.createElement('canvas');large.width=large.height=2048;
      const tooLarge=large.captureStream().getTracks()[0];tooLarge.enabled=false;
      large.getContext('2d').fillRect(0,0,1,1);
      if(error(()=>frame(tooLarge,0))!=='NotSupportedError')throw Error('disabled frame budget');
      const bad=document.createElement('canvas'), b=bad.getContext('2d');
      b.fillRect(.5,0,1,1);
      const unsupported=bad.captureStream().getTracks()[0];
      out.push(error(()=>frame(unsupported,0)));
      const foreign=document.implementation.createHTMLDocument('').createElement('canvas');
      out.push(!!foreign.getContext('2d'),error(()=>foreign.captureStream()),error(()=>foreign.transferControlToOffscreen()));
      const inert=document.implementation.createHTMLDocument('');
      const adopted=document.createElement('canvas'), track=adopted.captureStream().getTracks()[0];
      adopted.getContext('2d').fillRect(0,0,1,1);
      inert.adoptNode(adopted);out.push(frame(track,0));
      return out;
    })()"#,
    );
    assert_eq!(
        answer,
        r#"[null,"TypeError","TypeError",[1,0,0,255],null,null,[2,0,0,255],null,[2,0,0,255],null,[0,0,0,255],[3,0,0,255],[1,0,0,255],"live",null,true,null,null,[4,0,0,255],false,null,null,2,2,null,"ended",false,"NotSupportedError",true,"NotSupportedError","NotSupportedError",null]"#
    );
}

#[test]
fn canvas_capture_stream_membership_brands_and_child_lifetime() {
    let answer = canvas_host_probe(
        r#"(() => {
      const host=__canvasRestoreHost,c=document.createElement('canvas');
      const [a]=c.captureStream().getTracks(), b=a.clone();
      const seq=new MediaStream([a,b,a]),copy=new MediaStream(seq),fork=seq.clone();
      const out=[seq.getTracks().length,copy.getVideoTracks()[0]===a,fork.getTracks()[1]!==b,seq.getTrackById('missing')];
      seq.removeTrack(a);seq.removeTrack(a);seq.addTrack(b);seq.addTrack(a);
      out.push(seq.getTracks()[0]===b,seq.getTracks()[1]===a);
      const error=f=>{try{f();return null}catch(e){return e.name}};
      for(const arg of [null,1,{},[{}]])out.push(error(()=>new MediaStream(arg)));
      out.push(error(()=>seq.addTrack({})),error(()=>seq.removeTrack({})));
      a.contentHint='text';a.contentHint='bogus';
      out.push(a.contentHint,a.getCaptureHandle(),a.stats,a.label===b.getSettings().deviceId,a.getCapabilities().width.max,a.getConstraints());
      a.applyConstraints().catch(()=>{});
      MediaStreamTrack.prototype.applyConstraints.call({}).catch(()=>{});
      const f=document.createElement('iframe');document.body.append(f);
      const win=f.contentWindow,child=win.document.createElement('canvas'),s=child.captureStream(),t=s.getTracks()[0];
      out.push(MediaStream.prototype.getTracks.call(s)[0]===t,error(()=>host.takeCanvasFrame(t,100)));
      const getter=Object.getOwnPropertyDescriptor(MediaStreamTrack.prototype,'readyState').get;
      f.remove();
      out.push(getter.call(t),s.active,host.takeCanvasFrame(t,200));
      const channel=new MessageChannel();
      for(const obj of [a,seq,new OffscreenCanvas(1,1)])
        out.push(error(()=>channel.port1.postMessage({obj})));
      channel.port1.close();channel.port2.close();
      return out;
    })()"#,
    );
    assert_eq!(
        answer,
        r#"[2,true,true,null,true,true,"TypeError","TypeError","TypeError","TypeError","TypeError","TypeError","text",null,null,true,300,{},true,"SecurityError","ended",false,null,"DataCloneError","DataCloneError","DataCloneError"]"#
    );
}

#[test]
fn canvas_capture_transfer_guards_and_restore() {
    let answer = canvas_host_probe(
        r#"(() => {
      const h=__canvasRestoreHost,c=document.createElement('canvas');
      c.width=c.height=1;
      const error=f=>{try{f();return null}catch(e){return e.name}};
      const out=[h.readContext({}),h.size({}),error(()=>h.restoreJSON(c,'[]'))];
      const o=c.transferControlToOffscreen();
      out.push(error(()=>h.restoreJSON(c,'[]')),error(()=>o.getContext()),error(()=>o.getContext('bad')));
      for(const name of ['webgl','webgl2','webgpu','bitmaprenderer'])out.push(o.getContext(name));
      const source=new OffscreenCanvas(7,4),bare=h.cloneOffscreen(source,[source]);out.push(bare.width,bare.height);
      const ctx=o.getContext('2d');
      ctx.fillStyle='#ff0000';ctx.fillRect(0,0,1,1);
      const bitmap=o.transferToImageBitmap();
      out.push(Array.from(h.snapshotImageSource(c).rgba),Array.from(h.snapshotImageSource(bitmap).rgba));
      for(const name of ['webgl','webgl2','2d']){
        const other=document.createElement('canvas'),otherCtx=other.getContext(name);
        out.push(otherCtx===other.getContext(name),error(()=>other.transferControlToOffscreen()));
      }
      const ordinary=document.createElement('canvas'),gc=ordinary.getContext('2d');
      gc.putImageData(new ImageData(1,1),-10,0);
      out.push(error(()=>gc.fillRect.call({},0,0,1,1)));
      return out;
    })()"#,
    );
    assert_eq!(
        answer,
        r#"[null,null,"TypeError","InvalidStateError","TypeError","TypeError",null,null,null,null,7,4,[0,0,0,0],[255,0,0,255],true,"InvalidStateError",true,"InvalidStateError",true,"InvalidStateError","TypeError"]"#
    );
}

#[test]
fn canvas_capture_tainted_offscreen_and_foreign_adoption_fail_closed() {
    let answer = canvas_host_probe(
        r#"(() => {
      const host=__canvasRestoreHost,p=document.createElement('canvas'),off=p.transferControlToOffscreen();
      const f=document.createElement('iframe');document.body.append(f);
      const other=f.contentWindow,child=other.document.createElement('canvas');
      const transferred=child.transferControlToOffscreen();
      const image=new other.Image(),ctx=off.getContext('2d');
      __canvasImageHost.setState(image,{complete:true,naturalWidth:2,naturalHeight:1,currentSrc:'https://other.example/pixel.png'});
      host.setOriginClean(image,false);
      ctx.drawImage(image,0,0);
      const error=f=>{try{f();return null;}catch(e){return e.name}};
      const out=[host.snapshotImageSource(off),error(()=>p.captureStream())];
      const target=document.createElement('canvas');
      target.getContext('2d').drawImage(off,0,0);
      out.push(error(()=>target.captureStream()));
      off.width=1;off.height=1;
      ctx.fillStyle='#ff0000';ctx.fillRect(0,0,1,1);
      out.push(Array.from(host.snapshotImageSource(p).rgba));
      document.adoptNode(child);
      out.push(error(()=>child.getContext('2d')),error(()=>child.transferControlToOffscreen()),host.snapshotPatternSource(child));
      return out;
    })()"#,
    );
    assert_eq!(
        answer,
        r#"[null,"SecurityError","SecurityError",[255,0,0,255],"InvalidStateError","InvalidStateError",null]"#
    );
}

#[test]
fn canvas_capture_releases_idle_track_and_detached_placeholder_after_gc() {
    with_page("<!doctype html><body>", |scope| {
        let (track, canvas, offscreen) = {
            v8::scope!(let inner,scope);
            eval(
                inner,
                r#"(()=>{
                const canvas=document.createElement('canvas');
                const off=canvas.transferControlToOffscreen();
                off.getContext('2d').fillRect(0,0,1,1);
                const stream=canvas.captureStream(10);
                globalThis.heldTrack=stream.getVideoTracks()[0];
                globalThis.heldOffscreen=off;
            })()"#,
            );
            let track = object(inner, "heldTrack");
            let canvas = object(inner, "heldTrack.canvas");
            let offscreen = object(inner, "heldOffscreen");
            (
                v8::Weak::new(inner, track),
                v8::Weak::new(inner, canvas),
                v8::Weak::new(inner, offscreen),
            )
        };
        scope.low_memory_notification();
        assert_eq!(
            json(
                scope,
                "[heldTrack.readyState,heldTrack.canvas.width,heldOffscreen.width]"
            ),
            r#"["live",300,300]"#
        );
        {
            v8::scope!(let inner,scope);
            eval(
                inner,
                "heldTrack.stop();delete globalThis.heldTrack;delete globalThis.heldOffscreen",
            );
        }
        for _ in 0..3 {
            scope.low_memory_notification();
        }
        assert!(track.to_local(scope).is_none(), "track still retained");
        assert!(
            canvas.to_local(scope).is_none(),
            "placeholder still retained"
        );
        assert!(
            offscreen.to_local(scope).is_none(),
            "backing still retained"
        );
    });
}

#[test]
fn canvas_capture_standard_intrinsic_size_and_live_settings() {
    let code = r#"(()=>{
       const host=__canvasRestoreHost,c=document.createElement('canvas'),p=document.createElement('canvas');
       c.width=p.width=16;c.height=p.height=8;
       const t=c.captureStream().getTracks()[0];
       const off=p.transferControlToOffscreen();
       c.width=20;c.height=4;
       p.setAttribute('width','91');
       return [t.getSettings().width,t.getSettings().height,host.layoutSize(c),host.layoutSize(p),p.width,off.width];
    })()"#;
    assert_eq!(
        canvas_mode_probe(code, DomConformance::default()),
        "[16,8,null,null,91,16]"
    );
    assert_eq!(
        canvas_mode_probe(code, DomConformance::Spec),
        "[20,4,null,[16,8],91,16]"
    );
}

#[test]
fn canvas_capture_dirty_reads_and_adoption_match_chrome158() {
    let oracle: serde_json::Value =
        serde_json::from_str(include_str!("canvas_capture_chrome158.json")).unwrap();
    let answer = canvas_host_probe(
        r#"(() => {
      const host=__canvasRestoreHost;
      const err=f=>{try{f();return null;}catch(e){return [e.name,e.message]}};
      const canvas=()=>document.createElement('canvas');
      const img=new Image(),c=canvas(),ctx=c.getContext('2d');
      __canvasImageHost.setState(img,{complete:true,naturalWidth:2,naturalHeight:1,currentSrc:'https://other.example/pixel.png'});
      host.setOriginClean(img,false);ctx.drawImage(img,0,0);
      const read=canvas().getContext('2d');
      const optionsTaint=err(()=>read.getImageData(0,0,1,1,{get colorSpace(){read.drawImage(img,0,0);return 'srgb'}}));
      const taintedReads=[err(()=>ctx.getImageData(0,0,1,1)),err(()=>c.toDataURL()),err(()=>c.toBlob(()=>{}))];
      const invalid=canvas(),cc=invalid.getContext('2d');
      const invalidDraw=[err(()=>cc.drawImage(img)),err(()=>cc.drawImage(img,NaN,0)),err(()=>invalid.captureStream())];
      const adoptedFrame=document.createElement('iframe');document.body.appendChild(adoptedFrame);
      const childCanvas=adoptedFrame.contentDocument.createElement('canvas'),track2=childCanvas.captureStream().getTracks()[0];
      document.adoptNode(childCanvas);adoptedFrame.remove();
      const adopted=[track2.readyState,track2.canvas===childCanvas];track2.stop();
      return {taintedReads,invalidDraw,adopted,optionsTaint};
    })()"#,
    );
    let actual: serde_json::Value = serde_json::from_str(&answer).unwrap();
    for key in ["taintedReads", "invalidDraw", "adopted", "optionsTaint"] {
        assert_eq!(actual[key], oracle["facts"][key], "{key}");
    }
}

#[test]
fn canvas_capture_validates_before_taint_and_reads_after_conversion() {
    let answer = canvas_host_probe(
        r#"(() => {
      const host=__canvasRestoreHost, canvas=document.createElement('canvas'), ctx=canvas.getContext('2d'),img=new Image();
      const err=f=>{try{f();return null;}catch(e){return e.name}};
      const out=[ctx.getImageData(0,0,1,1).data[3],typeof canvas.toDataURL(),err(()=>canvas.toBlob(()=>{}))];
      __canvasImageHost.setState(img,{complete:true,naturalWidth:2,naturalHeight:1,currentSrc:'https://other.example/pixel.png'});
      host.setOriginClean(img,false);
      out.push(err(()=>ctx.drawImage(img,0,0,0)),err(()=>ctx.drawImage(img,0,{valueOf(){throw RangeError()}})),err(()=>canvas.captureStream()));
      host.setOriginClean(img,true);
      ctx.drawImage(img,0,0,1,1);ctx.drawImage(img,0,0,1,1,0,0,1,1);
      out.push(err(()=>canvas.captureStream()));
      ctx.drawImage(img,{valueOf(){host.setOriginClean(img,false);return 0}},0);
      out.push(err(()=>canvas.captureStream()));
      canvas.width=1;
      out.push(err(()=>ctx.getImageData({valueOf(){host.setOriginClean(canvas,false);return 0}},0,1,1)));
      return out;
    })()"#,
    );
    assert_eq!(
        answer,
        r#"[0,"string",null,"TypeError","RangeError",null,null,"SecurityError","SecurityError"]"#
    );
}

#[test]
fn canvas_capture_pattern_respects_dirty_decoder_source() {
    let answer = canvas_host_probe(
        r#"(() => {
      const host=__canvasRestoreHost,video=document.createElement('video');
      host.setImageSourceState(video,'video');
      host.setImageSourcePixels(video,1,1,new Uint8Array([33,85,200,255]));
      const replay=()=>{
        const ctx=document.createElement('canvas').getContext('2d');
        ctx.fillStyle=ctx.createPattern(video,'repeat');ctx.fillRect(0,0,1,1);
        try{return host.snapshotJSON(ctx).includes('33,85,200,255');}
        catch(error){return error.name}
      };
      const clean=replay();
      host.setOriginClean(video,false);
      return [clean,replay(),host.snapshotImageSource(video)];
    })()"#,
    );
    assert_eq!(answer, r#"[true,"NotSupportedError",null]"#);
}

fn canvas_media_probe(code: &str) -> serde_json::Value {
    let mut answer = serde_json::Value::Null;
    with_page("<!doctype html><body></body>", |scope| {
        install_png_task_driver(scope);
        let document = object(scope, "document");
        let record = get_interface_record(scope, document)
            .unwrap()
            .to_object(scope)
            .unwrap();
        let key = v8::String::new(scope, "canvasHost").unwrap();
        let host = record.get(scope, key.into()).unwrap();
        let global = scope.get_current_context().global(scope);
        let key = v8::String::new(scope, "__sinkHost").unwrap();
        global.set(scope, key.into(), host);
        let key = v8::String::new(scope, "imageHost").unwrap();
        let image = record.get(scope, key.into()).unwrap();
        let key = v8::String::new(scope, "__sinkImage").unwrap();
        global.set(scope, key.into(), image);
        answer = run_png_async(scope, code);
        branch_coverage::save(scope);
    });
    answer
}

#[test]
fn canvas_capture_media_publication_matches_chrome158() {
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("canvas_media_sink_chrome158.json")).unwrap();
    let result = canvas_media_probe(
        r#"(async()=>{
      const host=__sinkHost,make=tag=>document.createElement(tag),drain=()=>{while(__pngStep()){}};
      const canvas=make('canvas'),v=make('video'),ctx=canvas.getContext('2d');
      canvas.width=8;canvas.height=4;v.muted=true;
      const notices=[],events=[],seen=[];
      host.setCanvasCaptureObserver((kind,item)=>notices.push([kind,item]));
      const stream=canvas.captureStream(0),[track]=stream.getTracks();
      document.body.append(v);
      for(const type of ['loadstart','loadedmetadata','loadeddata','canplay','canplaythrough','resize','playing','waiting','play','pause','ended','emptied'])v.addEventListener(type,()=>events.push(type));
      const state=()=>[v.readyState,v.networkState,v.videoWidth,v.videoHeight,v.paused,v.ended,v.duration===Infinity];
      const draw=(color,nowMs)=>{
        const id=v.requestVideoFrameCallback(()=>events.push('cancelled'));v.cancelVideoFrameCallback(id);
        v.requestVideoFrameCallback(function(now,m){
          'use strict';
          seen.push([m.width,m.height,m.presentedFrames,this===undefined,this===null,this===v,this===window,Number.isFinite(now),Number.isFinite(m.mediaTime),Number.isFinite(m.expectedDisplayTime)]);
        });
        track.requestFrame();ctx.fillStyle=color;ctx.fillRect(0,0,8,4);
        const frame=host.takeCanvasFrame(track,nowMs*1000);
        if(!host.presentCanvasFrame(v,track,frame,nowMs))throw Error('rejected');
        frame.close();drain();
        return Array.from(host.snapshotImageSource(v).rgba).slice(0,4);
      };
      v.srcObject=stream;
      let played=false;
      const playing=v.play().then(()=>{played=true});
      drain();await Promise.resolve();
      const before=state(),beforePlaying=played;
      const red=draw('red',100);
      await playing;
      const first=state();
      const withoutPaint=(enabled,nowMs)=>{
        track.enabled=enabled;track.requestFrame();
        if(host.takeCanvasFrame(track,nowMs*1000))throw Error('unexpected frame without repaint');
        return Array.from(host.snapshotImageSource(v).rgba).slice(0,4);
      };
      const disabledWithoutPaint=withoutPaint(false,320);
      const black=draw('red',360);
      const enabledWithoutPaint=withoutPaint(true,580);
      const blue=draw('blue',620);
      const shown=state();
      track.stop();host.selectedCanvasTrack(v);drain();
      const ended=state();
      const afterEvents=events.slice();
      v.srcObject=null;drain();
      return JSON.stringify({before,beforePlaying,first,red,disabledWithoutPaint,black,enabledWithoutPaint,blue,seen,shown,ended,events:afterEvents,reset:state()});
    })()"#,
    );
    assert_eq!(result, expected["result"]);
}

#[test]
fn canvas_capture_media_selection_registration_and_source_reset() {
    let result = canvas_media_probe(
        r#"(async()=>{
      const h=__sinkHost,make=tag=>document.createElement(tag),notices=[],drain=()=>{while(__pngStep()){}};
      const fail=fn=>{try{fn();return null}catch(e){return e.name}};
      const c=make('canvas'),v=make('video'),a=make('audio');
      const events=(kind,item)=>notices.push([kind,item]);
      const out=[fail(()=>h.setCanvasCaptureObserver({})),h.selectedCanvasTrack(v),fail(()=>h.selectedCanvasTrack(a))];
      h.setCanvasCaptureObserver(events);h.setCanvasCaptureObserver(events);
      const s=c.captureStream(),[t]=s.getTracks(),[clone]=s.clone().getTracks(),copy=t.clone();
      out.push(notices[0][1]===t,notices[1][1]===clone,notices[2][1]===copy);
      a.srcObject=s;
      v.srcObject=s;drain();out.push(h.selectedCanvasTrack(v)===t);
      s.addTrack(copy);s.removeTrack(t);out.push(h.selectedCanvasTrack(v)===copy);
      t.stop();t.stop();const stopped=t.clone();
      out.push(stopped.readyState);
      s.addTrack(clone);copy.stop();out.push(h.selectedCanvasTrack(v)===clone);
      v.load();drain();v.src='new-source';drain();
      v.srcObject=null;drain();out.push(h.selectedCanvasTrack(v));
      v.srcObject=s;drain();out.push(h.selectedCanvasTrack(v)===clone);
      h.setCanvasCaptureObserver(null);
      out.push(h.selectedCanvasTrack(v));
      clone.stop();
      out.push(notices.map(x=>x[0]));
      return JSON.stringify(out);
    })()"#,
    );
    assert_eq!(
        result,
        serde_json::json!([
            "TypeError",
            null,
            "TypeError",
            true,
            true,
            true,
            true,
            true,
            "ended",
            true,
            null,
            true,
            null,
            [
                "track", "track", "track", "video", "stream", "stream", "stop", "stream", "stop",
                "video", "video", "video", "video", "retire"
            ]
        ])
    );
}

#[test]
fn canvas_capture_media_rejects_replayed_foreign_or_unproved_frames() {
    let result = canvas_media_probe(
        r#"(async()=>{
      const h=__sinkHost,make=tag=>document.createElement(tag),drain=()=>{while(__pngStep()){}};
      const c=make('canvas'),ctx=c.getContext('2d'),v=make('video'),other=make('video');
      c.width=c.height=1;
      h.setCanvasCaptureObserver(()=>{});
      const stream=c.captureStream(0),[track]=stream.getTracks(),clone=track.clone();
      const push=(f,who=track,ts=10)=>h.presentCanvasFrame(v,who,f,ts);
      const draw=(color,time)=>{ctx.fillStyle=color;ctx.fillRect(0,0,c.width,c.height);track.requestFrame();return h.takeCanvasFrame(track,time)};
      const invalid=n=>{try{push({},track,n);return null}catch(e){return e.name}};
      const f=draw('red',10000);
      const out=[invalid(-1),invalid(Infinity),push(f),push(f,null)];
      v.srcObject=other.srcObject=stream;v.muted=true;
      const p=v.play();drain();
      const fake=new VideoFrame(c,{timestamp:10000});
      out.push(push({}),push(fake),push(f,clone));
      const newer=draw('blue',20000);out.push(push(f));f.close();fake.close();
      h.setOriginClean(c,false);out.push(push(newer));h.setOriginClean(c,true);
      const id=v.requestVideoFrameCallback(()=>out.push('cancelled'));
      out.push(push(newer),push(newer),h.presentCanvasFrame(other,track,newer,20));
      v.cancelVideoFrameCallback(id);newer.close();drain();await p;
      out.push(v.videoWidth,v.videoHeight,v.currentTime,v.webkitDecodedFrameCount,v.webkitDroppedFrameCount,v.getVideoPlaybackQuality().totalVideoFrames);
      out.push(Array.from(h.snapshotImageSource(other).rgba));
      const closed=draw('red',30000);closed.close();out.push(push(closed));
      c.width=2;const resized=draw('red',40000);out.push(push(resized));resized.close();drain();
      c.height=2;const tall=draw('blue',50000);out.push(push(tall));tall.close();drain();
      out.push(v.videoWidth,v.videoHeight,v.getVideoPlaybackQuality().totalVideoFrames);
      v.pause();drain();const frozen=draw('red',60000);out.push(push(frozen));frozen.close();
      v.srcObject=null;drain();out.push(h.snapshotImageSource(v),v.readyState,v.videoWidth);
      return JSON.stringify(out);
    })()"#,
    );
    assert_eq!(
        result,
        serde_json::json!([
            "TypeError",
            "TypeError",
            false,
            false,
            false,
            false,
            false,
            false,
            false,
            true,
            false,
            true,
            1,
            1,
            0.02,
            1,
            0,
            1,
            [0, 0, 255, 255],
            false,
            true,
            true,
            2,
            2,
            3,
            false,
            null,
            0,
            0
        ])
    );
}

#[test]
fn canvas_capture_media_cancels_stale_work_after_load_and_retire() {
    let result = canvas_media_probe(
        r#"(async()=>{
      const h=__sinkHost,make=tag=>document.createElement(tag),out=[],drain=()=>{while(__pngStep()){}};
      for(const mode of ['reload','retire','pause','twice']){
        h.setCanvasCaptureObserver(()=>{});
        const v=make('video'),c=make('canvas'),s=c.captureStream(0),[t]=s.getTracks();
        v.srcObject=s;v.muted=true;
        const played=v.play().then(()=>true,e=>e.name);drain();
        c.width=1;c.height=1;
        const ctx=c.getContext('2d');ctx.fillRect(0,0,1,1);
        let called=0;
        v.requestVideoFrameCallback(()=>called++);
        const frame=h.takeCanvasFrame(t,100);h.presentCanvasFrame(v,t,frame,10);frame.close();
        if(mode==='reload')v.load();
        if(mode==='retire')h.setCanvasCaptureObserver(null);
        if(mode==='pause')v.pause();
        if(mode==='twice'){
          t.requestFrame();ctx.fillRect(0,0,1,1);
          const f=h.takeCanvasFrame(t,200);h.presentCanvasFrame(v,t,f,20);f.close();
        }
        drain();out.push(called);
        if(mode!=='retire')out.push(await played);
      }
      return JSON.stringify(out);
    })()"#,
    );
    assert_eq!(
        result,
        serde_json::json!([0, "AbortError", 0, 1, "AbortError", 1, true])
    );
}

#[test]
fn canvas_capture_media_foreign_track_requires_same_principal() {
    for authorized in [true, false] {
        with_page("<!doctype html><body></body>", |scope| {
            install_png_task_driver(scope);
            eval(scope,"globalThis.originFrame=document.createElement('iframe');document.body.append(originFrame)");
            let top = scope.get_current_context();
            let global = top.global(scope);
            let child_document = object(scope, "originFrame.contentDocument");
            let child = child_document.get_creation_context(scope).unwrap();
            let principal = v8::String::new(scope, "https://a.example").unwrap();
            top.set_security_token(principal.into());
            child.set_security_token(principal.into());
            for (document, alias) in [
                (object(scope, "document"), "sinkHost"),
                (child_document, "sourceHost"),
            ] {
                let record = get_interface_record(scope, document)
                    .unwrap()
                    .to_object(scope)
                    .unwrap();
                let key = v8::String::new(scope, "canvasHost").unwrap();
                let host = record.get(scope, key.into()).unwrap();
                let key = v8::String::new(scope, alias).unwrap();
                global.set(scope, key.into(), host);
            }
            eval(scope, "sinkHost.setDocumentOrigin('https://a.example')");
            let origin = if authorized {
                "https://a.example"
            } else {
                "https://b.example"
            };
            let child_token = v8::String::new(scope, origin).unwrap();
            child.set_security_token(child_token.into());
            {
                let scope = &mut v8::ContextScope::new(scope, child);
                let document = object(scope, "document");
                let record = get_interface_record(scope, document)
                    .unwrap()
                    .to_object(scope)
                    .unwrap();
                let key = v8::String::new(scope, "canvasHost").unwrap();
                let host = record.get(scope, key.into()).unwrap();
                let key = v8::String::new(scope, "childHost").unwrap();
                child.global(scope).set(scope, key.into(), host);
                eval(scope, &format!("childHost.setDocumentOrigin('{origin}')"));
            }
            child.set_security_token(principal.into());
            let actual = json(
                scope,
                r#"(() => {
              const c=originFrame.contentDocument.createElement('canvas'),v=document.createElement('video');
              c.width=c.height=1;
              const events=[];
              sourceHost.setCanvasCaptureObserver(kind=>events.push(kind));
              sinkHost.setCanvasCaptureObserver(()=>{});
              v.srcObject=c.captureStream(0);
              const track=sinkHost.selectedCanvasTrack(v);
              const ctx=c.getContext('2d');ctx.fillStyle='red';ctx.fillRect(0,0,1,1);
              if(sinkHost.captureOwner(track)!==originFrame.contentDocument)throw Error("wrong owner");
              const frame=sourceHost.takeCanvasFrame(track,1000);
              const delivered=sinkHost.presentCanvasFrame(v,track,frame,5);
              frame.close();originFrame.remove();
              const stopped=sinkHost.captureOwner(track)===null && sinkHost.selectedCanvasTrack(v)===null;
              return [delivered,v.readyState,stopped,events];
            })()"#,
            );
            assert_eq!(
                actual,
                if authorized {
                    r#"[true,4,true,["track","stop"]]"#
                } else {
                    r#"[false,0,true,["track","stop"]]"#
                }
            );
            branch_coverage::save(scope);
        });
    }
}

#[test]
fn canvas_capture_media_resumes_a_ready_paused_sink_and_retires_tracks() {
    let result = canvas_media_probe(
        r#"(async()=>{
      const h=__sinkHost,make=tag=>document.createElement(tag),out=[],drain=()=>{while(__pngStep()){}};
      const v=make('video'),c=make('canvas');
      h.setCanvasCaptureObserver(()=>{});
      c.width=c.height=1;
      const ctx=c.getContext('2d'),stream=c.captureStream(0),[t]=stream.getTracks();
      v.srcObject=stream;v.muted=true;drain();
      out.push(v.getVideoPlaybackQuality().totalVideoFrames,v.webkitDecodedFrameCount);
      ctx.fillRect(0,0,1,1);
      const frame=h.takeCanvasFrame(t,100);
      out.push(h.presentCanvasFrame(v,t,frame,10),v.paused);
      frame.close();drain();
      let played=0;
      v.play().then(()=>played++);drain();await Promise.resolve();
      v.play().then(()=>played++);drain();await Promise.resolve();
      out.push(played);
      h.setCanvasCaptureObserver(null);
      t.requestFrame();ctx.fillRect(0,0,1,1);
      out.push(h.takeCanvasFrame(t,200)===null);
      return JSON.stringify(out);
    })()"#,
    );
    assert_eq!(result, serde_json::json!([0, 0, true, true, 2, true]));
}

#[test]
fn canvas_capture_media_host_demand_ignores_guest_hooks() {
    let result = canvas_media_probe(
        r#"(async()=>{
      const h=__sinkHost,make=tag=>document.createElement(tag),out=[],drain=()=>{while(__pngStep()){}};
      const v=make('video'),c=make('canvas'),notices=[];
      h.setCanvasCaptureObserver((kind,item)=>{if(kind==='video')notices.push([item===v,h.isCanvasVideoActive(item)])});
      c.width=c.height=1;
      const ctx=c.getContext('2d'),stream=c.captureStream(0),[t]=stream.getTracks();
      v.srcObject=stream;v.muted=true;drain();
      const fail=()=>{throw Error('guest getter')};
      for(const key of ['paused','readyState','srcObject'])Object.defineProperty(v,key,{get:fail});
      Object.defineProperty(stream,'getTracks',{get:fail});
      Object.defineProperty(t,'readyState',{get:fail});
      out.push(h.isCanvasVideoActive(v));
      ctx.fillRect(0,0,1,1);
      const frame=h.takeCanvasFrame(t,100);h.presentCanvasFrame(v,t,frame,10);frame.close();drain();
      out.push(h.isCanvasVideoActive(v));
      const p=v.play();drain();await p;out.push(h.isCanvasVideoActive(v));
      v.pause();drain();out.push(h.isCanvasVideoActive(v));
      t.stop();out.push(h.isCanvasVideoActive(v));drain();
      out.push(notices);
      return JSON.stringify(out);
    })()"#,
    );
    assert_eq!(
        result,
        serde_json::json!([
            true,
            false,
            true,
            false,
            false,
            [
                [true, true],
                [true, false],
                [true, true],
                [true, false],
                [true, false]
            ]
        ])
    );
}

#[test]
fn canvas_capture_media_source_owner_and_stream_wakeups() {
    let result = canvas_media_probe(
        r#"(async()=>{
      const h=__sinkHost,make=tag=>document.createElement(tag),out=[],drain=()=>{while(__pngStep()){}};
      const v=make('video'),c=make('canvas'),s=new MediaStream(),wake=[];
      h.setCanvasCaptureObserver((kind,item)=>{if(kind==='stream')wake.push([item===s,h.isCanvasVideoActive(v)])});
      v.muted=true;
      const play=v.play().catch(e=>e.name);v.pause();drain();
      out.push(await play);
      v.srcObject=s;drain();
      const [track]=c.captureStream().getTracks(),clone=track.clone();
      Object.defineProperty(track,'canvas',{get(){throw Error('guest canvas')}});
      out.push(h.captureOwner(null),h.captureOwner({}),h.captureOwner(c),h.captureOwner(Object.create(Object.getPrototypeOf(track))));
      out.push(h.captureOwner(track)===document,h.captureOwner(clone)===document);
      s.addTrack(track);s.addTrack(track);s.removeTrack(clone);
      s.removeTrack(track);s.removeTrack(track);
      track.stop();out.push(h.captureOwner(track));
      h.setCanvasCaptureObserver(null);
      out.push(h.captureOwner(clone),wake);
      return JSON.stringify(out);
    })()"#,
    );
    assert_eq!(
        result,
        serde_json::json!([
            "AbortError",
            null,
            null,
            null,
            null,
            true,
            true,
            null,
            null,
            [[true, true], [true, false]]
        ])
    );
}

#[test]
fn canvas_capture_media_old_epoch_track_cannot_register_a_clone() {
    let result = canvas_media_probe(
        r#"(async()=>{
      const h=__sinkHost,seen=[],canvas=document.createElement('canvas');
      h.setCanvasCaptureObserver(kind=>seen.push(kind));
      const stream=canvas.captureStream(),[old]=stream.getTracks();
      h.setCanvasCaptureObserver(kind=>seen.push('new-'+kind));
      const copy=old.clone(),[other]=stream.clone().getTracks();
      const [fresh]=canvas.captureStream().getTracks();
      return JSON.stringify([old.readyState,copy.readyState,other.readyState,h.captureOwner(copy)===null,h.captureOwner(fresh)===document,seen]);
    })()"#,
    );
    assert_eq!(
        result,
        serde_json::json!([
            "ended",
            "ended",
            "ended",
            true,
            true,
            ["track", "retire", "new-track"]
        ])
    );
}

#[test]
fn canvas_capture_media_enabled_change_revokes_presentation_not_frame_bytes() {
    let result = canvas_media_probe(
        r#"(async()=>{
      const h=__sinkHost,c=document.createElement('canvas'),v=document.createElement('video');
      c.width=c.height=1;
      h.setCanvasCaptureObserver(()=>{});
      const s=c.captureStream(0),[t]=s.getTracks(),ctx=c.getContext('2d');
      v.srcObject=s;
      const frame=ts=>{t.requestFrame();ctx.fillStyle='red';ctx.fillRect(0,0,1,1);return h.takeCanvasFrame(t,ts)};
      const out=[];
      const red=frame(1000);
      t.enabled=false;
      out.push(h.presentCanvasFrame(v,t,red,1),Array.from(h.snapshotImageSource(red).rgba));
      red.close();
      const black=frame(2000);t.enabled=true;
      out.push(h.presentCanvasFrame(v,t,black,2),Array.from(h.snapshotImageSource(black).rgba));
      black.close();
      const fresh=frame(3000);t.enabled=true;
      out.push(h.presentCanvasFrame(v,t,fresh,3));fresh.close();
      return JSON.stringify(out);
    })()"#,
    );
    assert_eq!(
        result,
        serde_json::json!([false, [255, 0, 0, 255], false, [0, 0, 0, 255], true])
    );
}

#[test]
fn canvas_capture_media_clear_owned_image_keeps_prior_pattern_snapshot() {
    let result = canvas_media_probe(
        r#"(async()=>{
      const h=__sinkHost,img=new Image(),frame=document.createElement('iframe');
      document.body.append(frame);
      const foreign=frame.contentDocument.createElement('img');
      const ctx=document.createElement('canvas').getContext('2d');
      const out=[null,{},Object.create(HTMLImageElement.prototype),ctx.canvas,document.createElement('video'),foreign].map(v=>h.clearImageSourcePixels(v));
      const fail=()=>{throw Error('guest property')};
      Object.defineProperty(img,'ownerDocument',{get:fail});Object.defineProperty(img,'localName',{get:fail});
      __sinkImage.setState(img,{complete:true,naturalWidth:1,naturalHeight:1,currentSrc:'data:x'});
      out.push(h.setImageSourcePixels(img,1,1,new Uint8Array([9,8,7,255])));
      const pattern=ctx.createPattern(img,'repeat');
      out.push(h.clearImageSourcePixels(img),h.snapshotImageSource(img),h.clearImageSourcePixels(img));
      ctx.fillStyle=pattern;ctx.fillRect(0,0,1,1);
      out.push(JSON.parse(h.snapshotJSON(ctx))[0][2].__canvasPattern.rgba);
      out.push(h.setImageSourcePixels(img,1,1,new Uint8Array([1,2,3,255])),Array.from(h.snapshotImageSource(img).rgba));
      frame.contentDocument.adoptNode(img);out.push(h.clearImageSourcePixels(img));
      return JSON.stringify(out);
    })()"#,
    );
    assert_eq!(
        result,
        serde_json::json!([
            false,
            false,
            false,
            false,
            false,
            false,
            true,
            true,
            null,
            true,
            [9, 8, 7, 255],
            true,
            [1, 2, 3, 255],
            false
        ])
    );
}

#[test]
fn canvas_lazy_image_snapshot_and_pattern_match_chrome158() {
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("canvas_lazy_image_chrome158.json")).unwrap();
    let result = canvas_media_probe(
        r#"(async()=>{
      const h=__sinkHost,img=new Image(),context=()=>document.createElement('canvas').getContext('2d');
      const calls=[],red=new Uint8Array([255,0,0,255]),blue=new Uint8ClampedArray([0,0,255,255]);
      h.setImagePixelResolver((image,url)=>{
        if(image!==img)throw Error('wrong image');
        calls.push(url);
        return {width:1,height:1,rgba:url==='data:red'?red:blue};
      });
      const load=async color=>{
        __sinkImage.setState(img,{complete:true,naturalWidth:1,naturalHeight:1,currentSrc:'data:'+color});
        await img.decode();
        return [img.complete,img.naturalWidth,img.naturalHeight];
      };
      const readPattern=pat=>{
        const ctx=context();ctx.fillStyle=pat;ctx.fillRect(0,0,1,1);
        return JSON.parse(h.snapshotJSON(ctx))[0][2].__canvasPattern.rgba;
      };
      const readBitmap=b=>Array.from(h.snapshotImageSource(b).rgba);
      const initial=await load('red');
      if(calls.length)throw Error('eager decode');
      const redPattern=context().createPattern(img,'repeat');
      if(calls.length!==1)throw Error('missing pattern decode');
      red[0]=0;
      const redBitmap=await createImageBitmap(img);
      const changed=await load('blue');
      if(calls.length!==1)throw Error('unexpected decode');
      const blueBitmap=await createImageBitmap(img);
      const bluePattern=context().createPattern(img,'repeat');
      const frameData=async item=>{
        const f=new VideoFrame(item,{timestamp:1});
        const rgba=new Uint8Array(f.allocationSize({format:'RGBA'}));await f.copyTo(rgba,{format:'RGBA'});
        const format=f.format;f.close();return [format,...rgba.slice(0,4)];
      };
      const frames=[await frameData(img),await frameData(redBitmap)];
      const source=context(),video=document.createElement('video');video.muted=true;
      source.canvas.width=source.canvas.height=1;
      h.setCanvasCaptureObserver(()=>{});
      const stream=source.canvas.captureStream(0),[track]=stream.getTracks();
      video.srcObject=stream;
      const played=video.play();while(__pngStep()){}
      source.fillStyle='blue';source.fillRect(0,0,1,1);
      const frame=h.takeCanvasFrame(track,1000);h.presentCanvasFrame(video,track,frame,1);frame.close();
      while(__pngStep()){}await played;
      const videoBitmap=await createImageBitmap(video);
      frames.push(await frameData(video),await frameData(videoBitmap));
      track.stop();
      __sinkImage.setState(img,null);
      if(calls.join()!=='data:red,data:blue')throw Error('wrong source');
      return JSON.stringify({initial,changed,frames,pixels:[readPattern(redPattern),readBitmap(redBitmap),readPattern(bluePattern),readBitmap(blueBitmap)]});
    })()"#,
    );
    assert_eq!(result, expected["result"]);
}

#[test]
fn canvas_lazy_image_ineligible_sources_and_retired_resolver_stay_idle() {
    let result = canvas_media_probe(
        r#"(async()=>{
      const h=__sinkHost,img=new Image(),ctx=document.createElement('canvas').getContext('2d');
      const state=complete=>__sinkImage.setState(img,{complete,naturalWidth:1,naturalHeight:1,currentSrc:'data:x'});
      const out=[],raw=new Uint8Array([1,2,3,255]);
      let calls=0;
      try{h.setImagePixelResolver({})}catch(e){out.push(e.name)}
      h.setImagePixelResolver(()=>{calls++;return {width:1,height:1,rgba:raw}});
      state(false);
      out.push(h.snapshotImageSource(img),ctx.createPattern(img,'repeat'));
      state(true);
      try{ctx.createPattern(img,'invalid')}catch(e){out.push(e.name)}
      h.setOriginClean(img,false);ctx.createPattern(img,'repeat');out.push(h.snapshotImageSource(img));
      h.setOriginClean(img,true);
      h.setImageSourcePixels(img,1,1,raw);
      out.push(Array.from(h.snapshotImageSource(img).rgba),calls);
      state(true);
      h.setImagePixelResolver(null);
      out.push(h.snapshotImageSource(img),calls);
      return JSON.stringify(out);
    })()"#,
    );
    assert_eq!(
        result,
        serde_json::json!([
            "TypeError",
            null,
            null,
            "SyntaxError",
            null,
            [1, 2, 3, 255],
            0,
            null,
            0
        ])
    );
}

#[test]
fn canvas_lazy_image_reentrant_source_replacement_and_invalid_output_fail_closed() {
    let result = canvas_media_probe(
        r#"(async()=>{
      const h=__sinkHost,out=[],ctx=document.createElement('canvas').getContext('2d');
      const value={width:1,height:1,rgba:new Uint8Array([1,2,3,255])};
      const ready=img=>__sinkImage.setState(img,{complete:true,naturalWidth:1,naturalHeight:1,currentSrc:'data:x'});
      for(const mode of ['clear','taint','replace','adopt','retire','exception','bad','unsupported','eager','recursive']){
        const img=new Image(),frame=document.createElement('iframe');document.body.append(frame);ready(img);
        let calls=0;
        h.setImagePixelResolver(source=>{
          calls++;
          if(mode==='clear')h.clearImageSourcePixels(source);
          if(mode==='taint')h.setOriginClean(source,false);
          if(mode==='replace')ready(source);
          if(mode==='adopt')frame.contentDocument.adoptNode(source);
          if(mode==='retire')h.setImagePixelResolver(null);
          if(mode==='exception')throw Error('decode failure');
          if(mode==='bad')return {width:2,height:1,rgba:value.rgba};
          if(mode==='unsupported')return null;
          if(mode==='eager')h.setImageSourcePixels(source,1,1,new Uint8Array([8,7,6,255]));
          if(mode==='recursive'){out.push(h.snapshotImageSource(source)===null);ctx.createPattern(source,'repeat')}
          return value;
        });
        const read=h.snapshotImageSource(img);
        out.push([calls,read?read.rgba[0]:null]);
        frame.remove();
      }
      return JSON.stringify(out);
    })()"#,
    );
    assert_eq!(
        result,
        serde_json::json!([
            [1, null],
            [1, null],
            [1, null],
            [1, null],
            [1, null],
            [1, null],
            [1, null],
            [1, null],
            [1, 8],
            true,
            [1, 1]
        ])
    );
}

#[test]
fn canvas_lazy_image_cross_realm_resolution_requires_a_live_authorized_owner() {
    with_page("<!doctype html><body></body>", |scope| {
        eval(scope,"globalThis.frameOwner=document.createElement('iframe');document.body.append(frameOwner)");
        let global = scope.get_current_context().global(scope);
        let top = scope.get_current_context();
        let child_doc = object(scope, "frameOwner.contentDocument");
        let child = child_doc.get_creation_context(scope).unwrap();
        for (expr, name, alias) in [
            ("document", "canvasHost", "topHost"),
            ("frameOwner.contentDocument", "canvasHost", "childHost"),
            ("frameOwner.contentDocument", "imageHost", "childImages"),
        ] {
            let document = object(scope, expr);
            let record = get_interface_record(scope, document)
                .unwrap()
                .to_object(scope)
                .unwrap();
            let key = v8::String::new(scope, name).unwrap();
            let host = record.get(scope, key.into()).unwrap();
            let key = v8::String::new(scope, alias).unwrap();
            global.set(scope, key.into(), host);
        }
        let before = json(
            scope,
            r#"(()=>{
          globalThis.ownerImage=frameOwner.contentDocument.createElement('img');
          childImages.setState(ownerImage,{complete:true,naturalWidth:1,naturalHeight:1,currentSrc:'data:x'});
          globalThis.hits=0;
          childHost.setImagePixelResolver(()=>{hits++;return {width:1,height:1,rgba:new Uint8Array([9,8,7,255])}});
          return [topHost.snapshotImageSource(ownerImage),hits];
        })()"#,
        );
        assert_eq!(before, "[null,0]");
        let token = v8::String::new(scope, "https://same.example").unwrap();
        top.set_security_token(token.into());
        child.set_security_token(token.into());
        eval(scope,"topHost.setDocumentOrigin('https://same.example');childHost.setDocumentOrigin('https://same.example')");
        let after = json(
            scope,
            r#"(()=>{
          const out=[Array.from(topHost.snapshotImageSource(ownerImage).rgba),hits];
          childHost.clearImageSourcePixels(ownerImage);
          childHost.setImagePixelResolver(()=>{hits++;frameOwner.remove();return {width:1,height:1,rgba:new Uint8Array([1,2,3,255])}});
          out.push(topHost.snapshotImageSource(ownerImage),childHost.snapshotImageSource(ownerImage),hits);
          return out;
        })()"#,
        );
        assert_eq!(after, "[[9,8,7,255],1,null,null,2]");
        branch_coverage::save(scope);
    });
}

#[test]
fn canvas_lazy_image_guard_ignores_guest_hooks_and_metadata_only_work() {
    let result = canvas_media_probe(
        r#"(async()=>{
      const h=__sinkHost,out=[];
      let hits=0,reads=0;
      const fail=()=>{reads++;throw Error('guest hook')};
      h.setImagePixelResolver((image,url)=>{
        hits++;
        if(url!=='data:99')throw Error('wrong source');
        return {width:1,height:1,rgba:new Uint8Array([4,3,2,255])};
      });
      let img;
      for(let n=0;n<100;n++){
        img=new Image();
        __sinkImage.setState(img,{complete:true,naturalWidth:1,naturalHeight:1,currentSrc:'data:'+n});
        if(!img.complete||img.naturalWidth!==1)throw Error('wrong metadata');
      }
      out.push(hits);
      for(const key of ['currentSrc','naturalWidth','naturalHeight','complete','ownerDocument'])Object.defineProperty(img,key,{get:fail});
      const frame=new VideoFrame(img,{timestamp:1});
      out.push(Array.from(h.snapshotImageSource(frame).rgba),hits,reads);
      frame.close();
      h.clearImageSourcePixels(img);
      h.setImagePixelResolver(()=>({width:1,height:1,get rgba(){return fail()}}));
      out.push(h.snapshotImageSource(img),reads);
      return JSON.stringify(out);
    })()"#,
    );
    assert_eq!(
        result,
        serde_json::json!([0, [4, 3, 2, 255], 1, 0, null, 0])
    );
}

#[test]
fn canvas_lazy_image_unproved_replacement_does_not_inherit_a_format() {
    let result = canvas_media_probe(
        r#"(async()=>{
      const h=__sinkHost,img=new Image(),raw=new Uint8Array([9,8,7,255]),out=[];
      __sinkImage.setState(img,{complete:true,naturalWidth:1,naturalHeight:1,currentSrc:'data:x'});
      h.setImagePixelResolver(()=>({width:1,height:1,rgba:raw}));
      const old=await createImageBitmap(img);
      h.setImageSourcePixels(img,1,1,raw);
      const format=item=>{try{return new VideoFrame(item,{timestamp:1}).format}catch(e){return e.name}};
      Object.prototype.frameFormat=Object.prototype.bitmapFormat='RGBA';
      try{out.push(format(img),format(await createImageBitmap(img)),format(old))}
      finally{delete Object.prototype.frameFormat;delete Object.prototype.bitmapFormat}
      __sinkImage.setState(img,{complete:true,naturalWidth:0,naturalHeight:0,currentSrc:'data:failed'});
      out.push(h.snapshotImageSource(img));try{await createImageBitmap(img)}catch(e){out.push(e.name)}
      img.src='data:next';
      out.push(h.snapshotImageSource(img));
      return JSON.stringify(out);
    })()"#,
    );
    assert_eq!(
        result,
        serde_json::json!([
            "NotSupportedError",
            "NotSupportedError",
            "BGRA",
            null,
            "NotSupportedError",
            null
        ])
    );
}

#[test]
fn canvas_lazy_image_resolver_never_receives_other_bitmap_sources() {
    let result = canvas_media_probe(
        r#"(async()=>{
      const h=__sinkHost,out=[];
      let calls=0;
      h.setImagePixelResolver(()=>{calls++;return null});
      const c=document.createElement('canvas'),ctx=c.getContext('2d');
      c.width=c.height=1;
      const data=new ImageData(new Uint8ClampedArray([8,9,10,255]),1,1);
      const bitmap=await createImageBitmap(data),nested=await createImageBitmap(bitmap);
      const off=new OffscreenCanvas(1,1);off.getContext('2d').fillRect(0,0,1,1);
      const backed=await createImageBitmap(off);
      const frame=new VideoFrame(off,{timestamp:1}),clone=new VideoFrame(frame,{timestamp:2});
      out.push(h.colorRecord(bitmap).bitmapFormat,h.colorRecord(nested).bitmapFormat,h.colorRecord(backed).bitmapFormat,clone.format);
      const flipped=await createImageBitmap(off,{imageOrientation:'flipY'});
      out.push(h.colorRecord(flipped));
      for(const source of [c,bitmap,document.createElement('video')])out.push(!!ctx.createPattern(source,'repeat'));
      frame.close();clone.close();
      out.push(calls);
      return JSON.stringify(out);
    })()"#,
    );
    assert_eq!(
        result,
        serde_json::json!(["BGRA", "BGRA", "RGBA", "RGBA", null, true, true, true, 0])
    );
}

#[test]
fn canvas_lazy_image_bitmap_replacement_revokes_direct_and_nested_format() {
    let result = canvas_media_probe(
        r#"(async()=>{
      const h=__sinkHost,img=new Image(),raw=new Uint8Array([9,8,7,255]),out=[];
      __sinkImage.setState(img,{complete:true,naturalWidth:1,naturalHeight:1,currentSrc:'data:x'});
      h.setImagePixelResolver(()=>({width:1,height:1,rgba:raw}));
      const old=await createImageBitmap(img),saved=await createImageBitmap(old);
      const format=item=>{try{return new VideoFrame(item,{timestamp:1}).format}catch(e){return e.name}};
      try{h.setImageSourcePixels(old,1,1,new Uint8Array(0))}catch(e){out.push(e.name)}
      out.push(format(old),h.setImageSourcePixels(old,1,1,new Uint8Array([1,2,3,255])));
      out.push(format(old),format(await createImageBitmap(old)),format(saved));
      out.push(Array.from(h.snapshotImageSource(old).rgba),Array.from(h.snapshotImageSource(saved).rgba));
      return JSON.stringify(out);
    })()"#,
    );
    assert_eq!(
        result,
        serde_json::json!([
            "TypeError",
            "BGRA",
            true,
            "NotSupportedError",
            "NotSupportedError",
            "BGRA",
            [1, 2, 3, 255],
            [9, 8, 7, 255]
        ])
    );
}

#[test]
fn canvas_draw_source_loaded_image_and_video_match_chrome158() {
    let control: serde_json::Value =
        serde_json::from_str(include_str!("canvas_draw_source_chrome158.json")).unwrap();
    let result = canvas_media_probe(
        r#"(async()=>{
      const h=__sinkHost,surface=(w,h)=>{const c=document.createElement('canvas');c.width=w;c.height=h;return c.getContext('2d')};
      const read=async ctx=>{
        const c=ctx.canvas,frame=new VideoFrame(c,{timestamp:0});
        const rgba=new Uint8Array(frame.allocationSize({format:'RGBA'}));await frame.copyTo(rgba,{format:'RGBA'});frame.close();
        const ops=JSON.parse(h.snapshotJSON(ctx));
        if(ops.length!==1||ops[0][0]!=='putImageData'||ops[0][1][0].data.join()!==rgba.join())throw Error('wrong raster snapshot');
        return [Array.from(ctx.getImageData(0,0,c.width,c.height).data),Array.from(rgba)];
      };
      let guestReads=0,pulls=0;
      const image=new Image(),ctx=surface(3,2);
      __sinkImage.setState(image,{complete:true,naturalWidth:3,naturalHeight:2,currentSrc:'https://localhost/pixel'});
      h.setImagePixelResolver(()=>{
        pulls++;
        const rgba=new Uint8Array(24);
        for(let i=0;i<24;i+=4){rgba[i]=255;rgba[i+3]=255}
        return {width:3,height:2,rgba};
      });
      const poison={get(){guestReads++;throw Error('guest')}};
      Object.defineProperty(image,'tagName',poison);Object.defineProperty(image,'nodeName',poison);
      ctx.drawImage(image,0,0);__sinkImage.setState(image,null);
      const red=await read(ctx);
      const overlay=surface(3,2);overlay.fillStyle='blue';overlay.fillRect(0,0,1,1);
      const bitmap=await createImageBitmap(overlay.canvas);
      ctx.drawImage(bitmap,0,0);
      for(const args of [[0,0,0,1],[0,0,1,0],[0,0,0,1,0,0,1,1],[0,0,1,0,0,0,1,1],[0,0,1,1,0,0,0,1],[0,0,1,1,0,0,1,0],[7,2,1,1,0,0,1,1]]){
        ctx.drawImage(bitmap,...args);
      }
      bitmap.close();
      const mixed=await read(ctx);
      h.setCanvasCaptureObserver(()=>{});
      const source=surface(1,1),target=surface(1,1),stream=source.canvas.captureStream(0),[track]=stream.getTracks();
      const video=document.createElement('video');video.muted=true;video.srcObject=stream;
      const played=video.play();while(__pngStep()){}
      const delivery=[];
      for(const color of ['red','blue']){
        source.fillStyle=color;track.requestFrame();source.fillRect(0,0,1,1);
        const frame=h.takeCanvasFrame(track,1000+delivery.length*1000);
        h.presentCanvasFrame(video,track,frame,delivery.length+1);frame.close();while(__pngStep()){}await played;
        target.drawImage(video,0,0);delivery.push(await read(target));
      }
      track.stop();
      const cross=new Image();
      __sinkImage.setState(cross,{complete:true,naturalWidth:3,naturalHeight:2,currentSrc:'https://other.example/pixel'});
      h.setOriginClean(cross,false);ctx.drawImage(cross,0,0);
      if(pulls!==1)throw Error('bad pixel resolver demand');
      let taint;try{ctx.getImageData(0,0,1,1)}catch(e){taint=e.name}
      const dest=surface(1,1);
      const invalid=(image,x=0)=>{try{dest.drawImage(image,x,0);return null}catch(e){return e.name}};
      const broken=new Image();
      __sinkImage.setState(broken,{complete:true,naturalWidth:0,naturalHeight:0,currentSrc:'data:invalid'});
      const closing=await createImageBitmap(overlay.canvas);
      const cases=[invalid({},{valueOf(){throw RangeError()}}),invalid(closing,{valueOf(){closing.close();return 0}}),
        invalid(surface(0,1).canvas),invalid(surface(1,0).canvas),invalid(new OffscreenCanvas(0,0)),invalid(broken),invalid(new Image()),
        invalid(document.createElementNS('http://www.w3.org/2000/svg','image')),invalid(document.createElement('video'))];
      for(const candidate of [broken,new Image(),cross]){
        for(const args of [[0,0,0,1],[0,0,0,1,0,0,1,1]]){
          try{dest.drawImage(candidate,...args);dest.getImageData(0,0,1,1);cases.push(null)}catch(e){cases.push(e.name)}
        }
      }
      const loading=new Image();
      __sinkImage.setState(loading,{complete:false,currentSrc:'http://other.example/pixel?pending'});
      for(const candidate of [loading,document.createElement('video')]){
        h.setOriginClean(candidate,false);
        try{dest.drawImage(candidate,0,0);dest.getImageData(0,0,1,1);cases.push(null)}catch(e){cases.push(e.name)}
      }
      return JSON.stringify({red,mixed,delivery,guestReads,taint,cases});
    })()"#,
    );
    assert_eq!(result, control["result"]);
}

#[test]
fn canvas_draw_source_requires_verified_pixels_without_reading_guest_aliases() {
    let result = canvas_media_probe(
        r#"(async()=>{
      const h=__sinkHost,img=new Image(),c=document.createElement('canvas');c.width=c.height=1;
      const ctx=c.getContext('2d'),out=[],fail=f=>{try{f();return null}catch(e){return e.name}};
      const draw=(s,...a)=>{
        const error=fail(()=>ctx.drawImage(s,...a));
        if(error==='NotSupportedError')throw Error('valid draw threw');
        if(error)return error;
        const read=fail(()=>ctx.getImageData(0,0,1,1));
        if(read)c.width=1;
        return read;
      };
      const data=new Uint8Array([0,0,255,255]);
      const load=()=>__sinkImage.setState(img,{complete:true,naturalWidth:1,naturalHeight:1,currentSrc:'data:x'});
      out.push(draw({},0,0),draw(img,0,0),draw(document.createElement('video'),0,0));
      load();
      out.push(draw(img,0,0));
      h.setImagePixelResolver(()=>({width:1,height:1,rgba:data}));
      out.push(draw(img,.5,0),draw(img,0,.5),draw(img,0,0,2,2));
      ctx.fillStyle='red';ctx.fillRect(0,0,1,1);load();data[3]=0;
      ctx.drawImage(img,0,0);out.push(Array.from(ctx.getImageData(0,0,1,1).data));
      load();data[3]=128;out.push(draw(img,0,0));data[3]=255;load();
      const other=document.createElement('canvas');other.width=2;other.height=1;
      out.push(draw(other,0,0));
      other.width=1;other.height=2;out.push(draw(other,0,0));
      for(const [key,val] of [['globalAlpha',0.5],['globalCompositeOperation','copy'],['shadowOffsetX',1],['shadowOffsetY',1],['shadowBlur',1],['shadowColor','red'],['filter','blur(1px)']]){
        const original=ctx[key];ctx[key]=val;out.push(draw(img,0,0));ctx[key]=original;
      }
      delete ctx.filter;
      ctx.scale(2,2);out.push(draw(img,0,0));c.width=1;
      out.push(draw(img,0,0),Array.from(ctx.getImageData(0,0,1,1).data));
      return JSON.stringify(out);
    })()"#,
    );
    let no = "NotSupportedError";
    assert_eq!(
        result,
        serde_json::json!([
            "TypeError",
            null,
            null,
            no,
            no,
            no,
            no,
            [255, 0, 0, 255],
            no,
            no,
            no,
            no,
            no,
            no,
            no,
            no,
            no,
            no,
            no,
            null,
            [0, 0, 255, 255]
        ])
    );
}

#[test]
fn canvas_draw_source_mixed_fill_upload_restore_and_unproved_readback() {
    let result = canvas_media_probe(
        r#"(async()=>{
      const h=__sinkHost,c=document.createElement('canvas'),s=document.createElement('canvas');
      c.width=c.height=s.height=1;s.width=1;
      const ctx=c.getContext('2d'),src=s.getContext('2d'),out=[];
      const fail=f=>{try{f();return null}catch(e){return e.name}};
      src.fillStyle='red';src.fillRect(0,0,1,1);
      out.push(fail(()=>ctx.drawImage.call({},s,{valueOf(){throw Error('wrong order')}},0)));
      const frame=new VideoFrame(s,{timestamp:1});frame.close();out.push(fail(()=>ctx.drawImage(frame,0,0)));
      ctx.drawImage(s,0,0);
      const read=()=>Array.from(ctx.getImageData(0,0,1,1).data);
      out.push(read(),h.rasterProofJSON(c));
      for(const args of [[0,0,0,1],[0,0,1,0],[0,0,0,1,0,0,1,1],[0,0,1,0,0,0,1,1],[0,0,1,1,0,0,0,1],[0,0,1,1,0,0,1,0],[7,2,1,1,0,0,1,1]]){
        ctx.drawImage(s,...args);
      }
      out.push(read());
      ctx.fillStyle='blue';ctx.fillRect(0,0,1,1);out.push(read(),Array.from(h.snapshotImageSource(c).rgba));
      ctx.drawImage(s,0,0,2,2);
      out.push(fail(read),fail(()=>h.snapshotJSON(ctx)),h.snapshotImageSource(c),fail(()=>new VideoFrame(c,{timestamp:0})));
      ctx.putImageData(new ImageData(1,1),0,0);
      out.push(read());
      c.width=1;
      ctx.filter='none';ctx.drawImage(s,0,0);
      out.push(read());
      ctx.drawImage(s,0,0,2,2);c.width=1;out.push(read());
      return JSON.stringify(out);
    })()"#,
    );
    let no = "NotSupportedError";
    assert_eq!(
        result,
        serde_json::json!([
            "TypeError",
            "InvalidStateError",
            [255, 0, 0, 255],
            null,
            [255, 0, 0, 255],
            [0, 0, 255, 255],
            [0, 0, 255, 255],
            no,
            no,
            null,
            no,
            [0, 0, 0, 0],
            [255, 0, 0, 255],
            [0, 0, 0, 0]
        ])
    );
}

#[test]
fn canvas_draw_source_frozen_diagnostics_taint_during_decode_and_clipped_draws() {
    let result = canvas_media_probe(
        r#"(async()=>{
      const h=__sinkHost,out=[],surface=()=>{const c=document.createElement('canvas');c.width=c.height=1;return c};
      const fail=f=>{try{f();return null}catch(e){return e.name}};
      const c=surface(),source=surface(),ctx=c.getContext('2d'),src=source.getContext('2d');
      out.push(h.rasterProofJSON({}),h.rasterProofJSON(surface()),h.rasterProofJSON(c));
      src.fillStyle='red';src.fillRect(0,0,1,1);ctx.drawImage(source,0,0);
      for(const args of [[0,2,1,1],[0,0,-1,1],[0,0,1,-1]])ctx.drawImage(source,...args,0,0,1,1);
      const read=()=>Array.from(ctx.getImageData(0,0,1,1).data);
      out.push(read());
      Object.freeze(ctx._ops);ctx.drawImage(source,0,0);
      out.push(h.snapshotImageSource(c),fail(read));
      c.width=1;out.push(h.snapshotJSON(ctx),read());
      ctx.drawImage(source,0,0);out.push(read(),JSON.parse(h.snapshotJSON(ctx)).length);
      const image=new Image(),target=surface(),dest=target.getContext('2d');
      __sinkImage.setState(image,{complete:true,naturalWidth:1,naturalHeight:1,currentSrc:'data:x'});
      h.setImagePixelResolver(img=>{h.setOriginClean(img,false);return {width:1,height:1,rgba:new Uint8Array([9,8,7,255])}});
      dest.drawImage(image,0,0);
      out.push(fail(()=>dest.getImageData(0,0,1,1)),fail(()=>target.captureStream()),h.snapshotImageSource(target));
      return JSON.stringify(out);
    })()"#,
    );
    assert_eq!(
        result,
        serde_json::json!([
            null,
            null,
            "[]",
            [255, 0, 0, 255],
            null,
            "NotSupportedError",
            "[]",
            [0, 0, 0, 0],
            [255, 0, 0, 255],
            1,
            "SecurityError",
            "SecurityError",
            null
        ])
    );
}

#[test]
fn canvas_draw_source_real_child_video_and_image_require_a_trusted_principal() {
    with_page("<!doctype html><body></body>", |scope| {
        eval(scope,"globalThis.childFrame=document.createElement('iframe');document.body.append(childFrame)");
        let global = scope.get_current_context().global(scope);
        let top = scope.get_current_context();
        let child_doc = object(scope, "childFrame.contentDocument");
        let child = child_doc.get_creation_context(scope).unwrap();
        for (expr, name, alias) in [
            ("document", "canvasHost", "topHost"),
            ("childFrame.contentDocument", "canvasHost", "childHost"),
            ("childFrame.contentDocument", "imageHost", "childImages"),
        ] {
            let document = object(scope, expr);
            let record = get_interface_record(scope, document)
                .unwrap()
                .to_object(scope)
                .unwrap();
            let key = v8::String::new(scope, name).unwrap();
            let host = record.get(scope, key.into()).unwrap();
            let key = v8::String::new(scope, alias).unwrap();
            global.set(scope, key.into(), host);
        }
        let before = json(
            scope,
            r#"(()=>{
          const make=tag=>childFrame.contentDocument.createElement(tag),source=make('canvas');
          source.width=source.height=1;
          globalThis.fromImage=make('img');globalThis.fromVideo=make('video');
          childImages.setState(fromImage,{complete:true,naturalWidth:1,naturalHeight:1,currentSrc:'data:x'});
          childHost.setImagePixelResolver(()=>({width:1,height:1,rgba:new Uint8Array([9,8,7,255])}));
          childHost.setCanvasCaptureObserver(()=>{});
          const stream=source.captureStream(0),[track]=stream.getTracks(),ctx=source.getContext('2d');
          fromVideo.srcObject=stream;
          ctx.fillStyle='red';ctx.fillRect(0,0,1,1);
          const frame=childHost.takeCanvasFrame(track,1000);
          if(!childHost.presentCanvasFrame(fromVideo,track,frame,1))throw Error('missing child video');
          frame.close();
          globalThis.copyFromChild=source=>{
            const c=document.createElement('canvas');c.width=c.height=1;
            const ctx=c.getContext('2d');ctx.drawImage(source,0,0);
            const pixels=topHost.snapshotImageSource(c);return pixels&&Array.from(pixels.rgba);
          };
          return [copyFromChild(fromVideo),copyFromChild(fromImage)];
        })()"#,
        );
        assert_eq!(before, "[null,null]");
        let token = v8::String::new(scope, "https://same.example").unwrap();
        top.set_security_token(token.into());
        child.set_security_token(token.into());
        eval(scope,"topHost.setDocumentOrigin('https://same.example');childHost.setDocumentOrigin('https://same.example')");
        let after = json(
            scope,
            r#"(()=>{
          const out=[copyFromChild(fromVideo),copyFromChild(fromImage)];
          childFrame.remove();out.push(copyFromChild(fromImage));return out;
        })()"#,
        );
        assert_eq!(after, "[[255,0,0,255],[9,8,7,255],null]");
        branch_coverage::save(scope);
    });
}

#[cfg(feature = "host-internals")]
#[path = "event_host_contract_tests.rs"]
mod event_host;

/// `showModal()` / `close()` / `remove()` mirror into the rtdom modal-dialog
/// chronology (`Tree::modal_dialog_stack`, miaskiewicz/turbo-dom#670). This
/// proves the host's own showModal binding records open order and carries it
/// through a close + reopen so a later consumer (layout, `LayoutSnapshot`,
/// turbo-surf) can tell "dialog B is in front of dialog A" from the native tree.
#[test]
fn show_modal_mirrors_the_dialog_into_the_rtdom_modal_chronology_stack() {
    with_page(
        "<!doctype html><dialog id=a></dialog><dialog id=b></dialog>",
        |scope| {
            eval(scope, "document.querySelector('#a').showModal()");
            eval(scope, "document.querySelector('#b').showModal()");
            DOM.with(|dom| {
                let dom = dom.borrow();
                let dom = dom.as_ref().unwrap();
                let stack = dom.tree.modal_dialog_stack();
                assert_eq!(
                    stack.len(),
                    2,
                    "both opened dialogs must sit in the stack"
                );
                let (a_handle, a_seq) = stack[0];
                let (b_handle, b_seq) = stack[1];
                assert!(a_seq < b_seq, "chronology must be strictly monotonic");
                assert_eq!(
                    dom.tree.get_attribute(a_handle, "id").as_deref(),
                    Some("a")
                );
                assert_eq!(
                    dom.tree.get_attribute(b_handle, "id").as_deref(),
                    Some("b")
                );
                assert_eq!(dom.tree.top_modal_dialog(), Some(b_handle));
            });
            // Close A — B's sequence stays as it was, so chronology survives.
            eval(scope, "document.querySelector('#a').close()");
            let b_seq_after_close = DOM.with(|dom| {
                let dom = dom.borrow();
                let dom = dom.as_ref().unwrap();
                let stack = dom.tree.modal_dialog_stack();
                assert_eq!(stack.len(), 1, "only B remains after closing A");
                let (handle, seq) = stack[0];
                assert_eq!(dom.tree.get_attribute(handle, "id").as_deref(), Some("b"));
                seq
            });
            // Reopen A — its new sequence must be strictly greater than B's.
            eval(scope, "document.querySelector('#a').showModal()");
            DOM.with(|dom| {
                let dom = dom.borrow();
                let dom = dom.as_ref().unwrap();
                let stack = dom.tree.modal_dialog_stack();
                assert_eq!(stack.len(), 2, "A reopened on top of B");
                let (b_handle, b_seq) = stack[0];
                let (a_handle, a_seq) = stack[1];
                assert_eq!(
                    dom.tree.get_attribute(b_handle, "id").as_deref(),
                    Some("b")
                );
                assert_eq!(
                    dom.tree.get_attribute(a_handle, "id").as_deref(),
                    Some("a")
                );
                assert_eq!(b_seq, b_seq_after_close, "B keeps its original sequence");
                assert!(
                    a_seq > b_seq,
                    "a reopened dialog gets a strictly greater sequence"
                );
            });
            // remove() pops a modal from the chronology stack too.
            eval(scope, "document.querySelector('#a').remove()");
            DOM.with(|dom| {
                let dom = dom.borrow();
                let dom = dom.as_ref().unwrap();
                let ids: Vec<Option<String>> = dom
                    .tree
                    .modal_dialog_stack()
                    .iter()
                    .map(|&(h, _)| dom.tree.get_attribute(h, "id").map(|v| v.to_string()))
                    .collect();
                assert_eq!(ids, vec![Some("b".to_string())]);
            });
        },
    );
}

/// `.show()` is a non-modal dialog opening: it must NOT appear in the modal-dialog
/// chronology stack. A popover opening likewise stays out of this typed surface
/// (miaskiewicz/turbo-dom#670 leaves other typed top-layer surfaces explicit-unknown).
#[test]
fn non_modal_show_and_popover_stay_out_of_the_modal_chronology_stack() {
    with_page(
        "<!doctype html><dialog id=a></dialog><div id=p popover=auto></div>",
        |scope| {
            eval(scope, "document.querySelector('#a').show()");
            eval(scope, "document.querySelector('#p').showPopover()");
            DOM.with(|dom| {
                let dom = dom.borrow();
                let dom = dom.as_ref().unwrap();
                assert!(
                    dom.tree.modal_dialog_stack().is_empty(),
                    "neither .show() nor a popover should enter the modal-dialog stack"
                );
                assert_eq!(dom.tree.top_modal_dialog(), None);
            });
        },
    );
}
