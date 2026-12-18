use super::*;
use serde_json::Value;
use TouchPhase::*;

const HTML: &str = "<!doctype html><body><div id=a></div><div id=b></div>";

// Ordinary fixtures have no focusable control.
fn host_touch<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    document: v8::Local<'s, v8::Object>,
    phase: TouchPhase,
    points: &[TouchPoint<'s>],
    activate: fn(&mut v8::PinScope, v8::Local<v8::Object>),
) -> Result<TouchResult, TouchError> {
    super::host_touch(scope, document, phase, points, activate, |_, _| {})
}

fn page(run: impl FnOnce(&mut v8::PinScope)) {
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope,isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, HTML);
    run(scope);
    reset();
}

fn eval<'s>(scope: &mut v8::PinScope<'s, '_>, source: &str) -> v8::Local<'s, v8::Value> {
    let text = v8::String::new(scope, source).unwrap();
    v8::tc_scope!(let scope,scope);
    v8::Script::compile(scope, text, None)
        .and_then(|code| code.run(scope))
        .unwrap_or_else(|| {
            panic!(
                "{}\n{source}",
                crate::browser_env::crate_surface::harness_tests::thrown(scope.exception(), scope)
            )
        })
}

fn object<'s>(scope: &mut v8::PinScope<'s, '_>, source: &str) -> v8::Local<'s, v8::Object> {
    v8::Local::try_from(eval(scope, source)).unwrap()
}

fn point(hit: v8::Local<v8::Object>, identifier: i32, x: f64) -> TouchPoint {
    TouchPoint {
        identifier,
        hit,
        internal_hit: false,
        client: [x, 20.0],
        page: [x, 20.0],
        screen: [x, 20.0],
        radius: [2.0, 3.0],
        force: 0.5,
        tap_count: 1,
    }
}

fn activate(scope: &mut v8::PinScope, document: v8::Local<v8::Object>) {
    notify_user_activation(scope, document);
    eval(scope, "navigator.userActivation.isActive=true");
}

fn verify(scope: &mut v8::PinScope, name: &str) {
    let control: Value = serde_json::from_str(include_str!("touch_device_chrome158.json")).unwrap();
    let actual: Value =
        serde_json::from_str(&eval(scope, "JSON.stringify(touchLog)").to_rust_string_lossy(scope))
            .unwrap();
    let expected = &control["results"][name];
    for (i, row) in expected.as_array().unwrap().iter().enumerate() {
        assert_eq!(&actual[i], row, "{name} event {i}");
    }
    assert_eq!(&actual, expected, "{name}");
}

fn probe(scope: &mut v8::PinScope, name: &str) {
    let probe = include_str!("touch_device_probe.js");
    eval(scope,&format!("Object.defineProperty(navigator,'userActivation',{{value:{{isActive:false}}}});({probe})('{name}')"));
}

#[test]
fn chrome_touch_controls() {
    use sha2::{Digest, Sha256};
    let control: Value = serde_json::from_str(include_str!("touch_device_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            Sha256::digest(include_bytes!("touch_device_probe.js"))
        ),
        control["probeSha256"]
    );
    for name in [
        "tap",
        "touchstart",
        "touchend",
        "pointerdown",
        "move",
        "cancel",
        "multi",
        "release",
        "redirect",
        "detach",
        "repeat",
        "switch",
        "shadow-open",
        "shadow-closed",
        "poison",
    ] {
        page(|scope| {
            probe(scope, name);
            let d = object(scope, "document");
            let a = object(scope, "document.getElementById('a')");
            let b = object(scope, "document.getElementById('b')");
            let mut first = point(a, 7, 20.0);
            let second = point(b, 9, 150.0);
            let start = host_touch(scope, d, Start, &[first], activate).unwrap();
            assert_eq!(start.pointer_ids, [2]);
            assert_eq!(start.touch_prevented, name == "touchstart");
            if name == "multi" {
                assert_eq!(
                    host_touch(scope, d, Start, &[second], activate)
                        .unwrap()
                        .pointer_ids,
                    [3]
                );
            }
            if matches!(
                name,
                "move" | "cancel" | "release" | "redirect" | "shadow-open" | "shadow-closed"
            ) {
                first = point(b, 7, 130.0);
                host_touch(scope, d, Move, &[first], activate).unwrap();
            }
            if name == "detach" {
                first.hit = b;
            }
            let end = host_touch(
                scope,
                d,
                if name == "cancel" { Cancel } else { End },
                &[first],
                activate,
            )
            .unwrap();
            assert_eq!(
                end.click_dispatched,
                matches!(
                    name,
                    "tap" | "pointerdown" | "detach" | "repeat" | "switch" | "poison"
                ),
                "{name}"
            );
            if name == "multi" {
                host_touch(scope, d, End, &[second], activate).unwrap();
            }
            if name == "switch" {
                let next = point(b, 7, 150.);
                for phase in [Start, End] {
                    host_touch(scope, d, phase, &[next], activate).unwrap();
                }
            }
            if name == "repeat" {
                assert_eq!(
                    host_touch(scope, d, Start, &[first], activate)
                        .unwrap()
                        .pointer_ids,
                    [3]
                );
                first.tap_count = 2;
                host_touch(scope, d, End, &[first], activate).unwrap();
            }
            verify(scope, name);
        });
    }
}

#[test]
fn rejects_bad_inputs_atomically() {
    use TouchError::*;
    page(|scope| {
        let doc = object(scope, "document");
        let a = object(scope, "document.getElementById('a')");
        let plain = object(scope, "Object.create(Element.prototype)");
        let detached = object(scope, "document.createElement('span')");
        let text = object(
            scope,
            "document.body.appendChild(document.createTextNode('text'))",
        );
        let p = point(a, 7, 3.);
        fn invalid<'s>(
            scope: &mut v8::PinScope<'s, '_>,
            document: v8::Local<'s, v8::Object>,
            phase: TouchPhase,
            points: &[TouchPoint<'s>],
            expected: TouchError,
        ) {
            assert_eq!(
                host_touch(scope, document, phase, points, notify_user_activation).unwrap_err(),
                expected
            );
        }
        invalid(scope, a, Start, &[p], Unavailable);
        invalid(scope, plain, Start, &[p], Unavailable);
        for bad in [plain, detached, text] {
            invalid(scope, doc, Start, &[p, point(bad, 9, 10.)], InvalidTarget);
        }
        for bad in [
            point(a, 9, f64::NAN),
            TouchPoint {
                radius: [1., -1.],
                ..p
            },
            TouchPoint { force: 1.2, ..p },
        ] {
            invalid(scope, doc, Start, &[bad], InvalidPoint);
        }
        invalid(scope, doc, Start, &[], InvalidSequence);
        invalid(scope, doc, Start, &[p, p], InvalidSequence);
        invalid(scope, doc, Move, &[p], InvalidSequence);
        invalid(scope, doc, Start, &[p; 11], Capacity);
        let all: Vec<_> = (0..10).map(|id| point(a, id, 10.)).collect();
        let start = host_touch(scope, doc, Start, &all, notify_user_activation).unwrap();
        assert_eq!(start.pointer_ids, (2..12).collect::<Vec<_>>());
        invalid(scope, doc, Start, &[p], Capacity);
        host_touch(scope, doc, Cancel, &all, notify_user_activation).unwrap();
        let start = host_touch(scope, doc, Start, &[p], notify_user_activation).unwrap();
        assert_eq!(start.pointer_ids, [12]);
        invalid(scope, doc, Start, &[p], InvalidSequence);
        fn reenter(scope: &mut v8::PinScope, doc: v8::Local<v8::Object>) {
            let a = object(scope, "document.getElementById('a')");
            let doc = v8::Local::new(scope, doc);
            assert_eq!(
                host_touch(
                    scope,
                    doc,
                    Start,
                    &[point(a, 77, 1.)],
                    notify_user_activation
                )
                .unwrap_err(),
                TouchError::Busy
            );
        }
        host_touch(scope, doc, End, &[p], reenter).unwrap();
    });
}

#[test]
fn per_target_batches_and_guest_trust() {
    page(|scope| {
        set_dom_conformance(scope, DomConformance::Spec);
        let doc = object(scope, "document");
        let a = object(scope, "document.getElementById('a')");
        let b = object(scope, "document.getElementById('b')");
        eval(
            scope,
            r#"
          const rows=[],a=document.getElementById('a'),b=document.getElementById('b');
          for (const type of ['touchstart','touchend']) document.addEventListener(type,e=>{
            rows.push([e.target.id,e.isTrusted,e.touches.length,e.targetTouches.length,Array.from(e.changedTouches,t=>t.identifier).join(':')]);
          });
          a.dispatchEvent(new TouchEvent('touchstart',{bubbles:true}));
          if (a.hasPointerCapture(2)) throw Error('guest armed device');
          for(const name of ['Touch','TouchEvent','PointerEvent','MouseEvent','InputDeviceCapabilities'])
            window[name]=function(){throw Error('guest constructor')};
          EventTarget.prototype.dispatchEvent=()=>{throw Error('guest dispatch')};
          if ('__touchDeviceFactory' in window || '__pointerNative' in window) throw Error('leaked capability');
        "#,
        );
        let all = [point(a, 2, 2.), point(a, 5, 3.), point(b, 6, 6.)];
        for phase in [Start, End] {
            assert!(
                !host_touch(scope, doc, phase, &all, notify_user_activation)
                    .unwrap()
                    .click_dispatched
            );
        }
        assert_eq!(
            eval(scope, "JSON.stringify(rows)").to_rust_string_lossy(scope),
            r#"[["a",false,0,0,""],["a",true,3,2,"2:5"],["b",true,3,1,"6"],["a",true,0,0,"2:5"],["b",true,0,0,"6"]]"#
        );
    });
}

#[test]
fn capture_loss_and_removal() {
    for removal in ["release", "move", "up", "end"] {
        page(|scope| {
            let d = object(scope, "document");
            let a = object(scope, "document.getElementById('a')");
            let b = object(scope, "document.getElementById('b')");
            eval(scope,"const a=document.getElementById('a'),lost=[]; document.addEventListener('lostpointercapture',e=>lost.push(e.target===document?'doc':e.target.id));");
            let first = point(a, 3, 1.);
            let mut last = first;
            host_touch(scope, d, Start, &[first], notify_user_activation).unwrap();
            if matches!(removal, "release" | "move") {
                host_touch(scope, d, Move, &[first], notify_user_activation).unwrap();
                if removal == "release" {
                    eval(scope, "a.releasePointerCapture(2)");
                } else {
                    eval(scope, "a.remove()");
                }
                last = point(b, 3, 130.);
            } else {
                eval(
                    scope,
                    &format!(
                        "a.addEventListener('{}',()=>a.remove())",
                        if removal == "up" {
                            "pointerup"
                        } else {
                            "touchend"
                        }
                    ),
                );
            }
            assert!(
                !host_touch(scope, d, End, &[last], notify_user_activation)
                    .unwrap()
                    .click_dispatched
            );
            assert_eq!(
                eval(scope, "lost.join()").to_rust_string_lossy(scope),
                if matches!(removal, "up" | "move") {
                    "doc"
                } else {
                    "a"
                }
            );
        });
    }
}

#[test]
fn frame_ownership_and_retirement() {
    for mode in ["frame", "retire", "navigation"] {
        page(|scope| {
            let parent = object(scope, "document");
            let d=object(scope,"const f=document.createElement('iframe'); document.body.append(f);f.contentDocument");
            let child = d.get_creation_context(scope).unwrap();
            let a=object(scope,"f.contentDocument.body.innerHTML='<div id=a></div><div id=b></div>';f.contentDocument.getElementById('a')");
            let first = point(a, 7, 20.);
            assert_eq!(
                host_touch(scope, parent, Start, &[first], notify_user_activation).unwrap_err(),
                TouchError::InvalidTarget
            );
            assert_eq!(
                host_touch(scope, d, Start, &[first], notify_user_activation).unwrap_err(),
                TouchError::Unavailable
            );
            {
                let child_scope = &mut v8::ContextScope::new(scope, child);
                probe(child_scope, "tap");
                host_touch(child_scope, d, Start, &[first], activate).unwrap();
            }
            if mode == "retire" {
                eval(scope, "f.remove()");
            }
            if mode == "navigation" {
                eval(
                    scope,
                    "f.remove();document.body.append(f);f.contentDocument",
                );
            }
            let child_scope = &mut v8::ContextScope::new(scope, child);
            let result = host_touch(child_scope, d, End, &[first], activate);
            if mode == "frame" {
                assert!(result.unwrap().click_dispatched);
            } else {
                assert_eq!(result.unwrap_err(), TouchError::Unavailable);
            }
            verify(child_scope, mode);
        });
    }
}

#[cfg(feature = "host-internals")]
#[test]
fn interrupted_delivery_is_abandoned() {
    for mode in ["terminate", "replace", "remove"] {
        page(|scope| {
            let d = object(scope, "document");
            let a = object(scope, "document.getElementById('a')");
            let p = point(a, 3, 1.);
            host_touch(scope, d, Start, &[p], notify_user_activation).unwrap();
            fn replace(scope: &mut v8::PinScope, _: v8::Local<v8::Object>) {
                install_independent_html_checked(scope, HTML);
            }
            fn terminate(scope: &mut v8::PinScope, _: v8::Local<v8::Object>) {
                let code = v8::String::new(scope, "0").unwrap();
                let script = v8::Script::compile(scope, code, None).unwrap();
                scope.terminate_execution();
                assert!(script.run(scope).is_none());
            }
            fn remove(scope: &mut v8::PinScope, _: v8::Local<v8::Object>) {
                host_internals::retire_context(scope.get_current_context());
            }
            let hook: fn(&mut v8::PinScope, v8::Local<v8::Object>) = match mode {
                "terminate" => terminate,
                "remove" => remove,
                _ => replace,
            };
            v8::tc_scope!(let scope,scope);
            assert_eq!(
                host_touch(scope, d, End, &[p], hook).unwrap_err(),
                TouchError::Interrupted
            );
            if mode == "terminate" {
                assert!(scope.is_execution_terminating());
                scope.cancel_terminate_execution();
                assert_eq!(
                    host_touch(scope, d, End, &[p], notify_user_activation).unwrap_err(),
                    TouchError::InvalidSequence
                );
            }
        });
    }
}

#[cfg(feature = "host-internals")]
#[test]
fn retire_mid_pointerup_stops_delivery() {
    page(|scope| {
        let d = object(scope, "document");
        let a = object(scope, "document.getElementById('a')");
        let p = point(a, 5, 1.);
        fn retire(scope: &mut v8::PinScope, _: v8::FunctionCallbackArguments, _: v8::ReturnValue) {
            host_internals::retire_context(scope.get_current_context());
        }
        let global = scope.get_current_context().global(scope);
        bind_method(scope, global, "retire", retire);
        eval(scope,"let ended=false; addEventListener('touchend',()=>ended=true); addEventListener('pointerup',()=>retire())");
        host_touch(scope, d, Start, &[p], notify_user_activation).unwrap();
        assert_eq!(
            host_touch(scope, d, End, &[p], notify_user_activation).unwrap_err(),
            TouchError::Interrupted
        );
        assert!(eval(scope, "!ended").is_true());
    });
}

#[test]
fn hover_clears_and_detached_touch_survives_gc() {
    page(|scope| {
        let d = object(scope, "document");
        eval(scope,"let entered=[],ended=false; document.addEventListener('mouseover',e=>entered.push(e.target.id));");
        {
            v8::scope!(let temporary,scope);
            let a = object(temporary, "document.getElementById('a')");
            let p = point(a, 7, 3.);
            host_touch(temporary, d, Start, &[p], notify_user_activation).unwrap();
            host_touch(temporary, d, End, &[p], notify_user_activation).unwrap();
            host_touch(temporary, d, Start, &[p], notify_user_activation).unwrap();
            eval(temporary,"(()=>{const a=document.getElementById('a');a.addEventListener('touchend',e=>ended=e.changedTouches[0].target===a);a.remove()})()");
        }
        scope.low_memory_notification();
        let b = object(scope, "document.getElementById('b')");
        host_touch(scope, d, End, &[point(b, 7, 3.)], notify_user_activation).unwrap();
        assert!(eval(scope, "ended && entered.join()==='a,b'").is_true());
    });
}

#[test]
fn no_cross_document_or_shadow_leak() {
    for mode in ["adopt", "shadow"] {
        page(|scope| {
            let d = object(scope, "document");
            let a = object(scope, "document.getElementById('a')");
            let b = object(scope, "document.getElementById('b')");
            let hidden=object(scope,"const hiddenRoot=document.body.appendChild(document.createElement('div')).attachShadow({mode:'closed'});hiddenRoot.appendChild(document.createElement('span'))");
            assert_eq!(
                host_touch(
                    scope,
                    d,
                    Start,
                    &[point(hidden, 1, 1.)],
                    notify_user_activation
                )
                .unwrap_err(),
                TouchError::InvalidTarget
            );
            host_touch(scope, d, Start, &[point(a, 1, 1.)], notify_user_activation).unwrap();
            eval(
                scope,
                "let leaked=false; document.addEventListener('touchend',()=>leaked=true)",
            );
            if mode == "adopt" {
                eval(scope,"document.implementation.createHTMLDocument().body.append(document.getElementById('a'))");
            } else {
                eval(scope, "hiddenRoot.append(document.getElementById('a'))");
            }
            assert_eq!(
                host_touch(scope, d, End, &[point(b, 1, 1.)], notify_user_activation).unwrap_err(),
                TouchError::Interrupted
            );
            assert!(eval(scope, "!leaked").is_true());
        });
    }
}

#[test]
fn fault_injection_limits_and_missing_factory() {
    page(|scope| {
        let d = object(scope, "document");
        let a = object(scope, "document.getElementById('a')");
        let forged = object(scope, "document.createElement('div')");
        let never_minted = v8::Integer::new_from_unsigned(scope, 1_000_000);
        forged.set_internal_field(0, never_minted.into());
        assert_eq!(
            host_touch(
                scope,
                d,
                Start,
                &[point(forged, 1, 1.)],
                notify_user_activation
            )
            .unwrap_err(),
            TouchError::InvalidTarget
        );
        let _dom = DomScope::for_object(scope, d);
        DOM.with(|state| state.borrow_mut().as_mut().unwrap().pointer.touch.last_id = i32::MAX);
        assert_eq!(
            host_touch(scope, d, Start, &[point(a, 1, 1.)], notify_user_activation).unwrap_err(),
            TouchError::Capacity
        );
        scope
            .get_current_context()
            .remove_slot::<pointer_events::TouchFactory>();
        assert_eq!(
            host_touch(scope, d, Start, &[point(a, 1, 1.)], notify_user_activation).unwrap_err(),
            TouchError::Unavailable
        );
    });
}

#[cfg(feature = "host-internals")]
#[test]
fn host_retirement_aborts_each_remaining_stage() {
    fn retire(scope: &mut v8::PinScope, _: v8::FunctionCallbackArguments, _: v8::ReturnValue) {
        host_internals::retire_context(scope.get_current_context());
    }
    for event in [
        "pointerover",
        "pointerenter",
        "pointerdown",
        "touchstart",
        "gotpointercapture",
        "pointermove",
        "lostpointercapture",
        "pointerout",
        "pointerleave",
        "touchend",
        "mouseover",
        "mousemove",
        "mousedown",
        "mouseup",
        "click",
        "dblclick",
        "explicit-release",
    ] {
        page(|scope| {
            let d = object(scope, "document");
            let a = object(scope, "document.getElementById('a')");
            let mut p = point(a, 5, 1.);
            p.tap_count = 2;
            let global = scope.get_current_context().global(scope);
            bind_method(scope, global, "retire", retire);
            let kind = if event == "explicit-release" {
                "lostpointercapture"
            } else {
                event
            };
            eval(scope,&format!("let retired=false;document.addEventListener('{kind}',()=>{{retired=true;retire()}},{{capture:true,once:true}})"));
            let mut result = host_touch(scope, d, Start, &[p], notify_user_activation);
            if matches!(event, "pointermove" | "explicit-release") {
                result = host_touch(scope, d, Move, &[p], notify_user_activation);
                if event == "explicit-release" {
                    eval(
                        scope,
                        "document.getElementById('a').releasePointerCapture(2)",
                    );
                }
            }
            if result.is_ok() {
                result = host_touch(scope, d, End, &[p], notify_user_activation);
            }
            assert_eq!(result.unwrap_err(), TouchError::Interrupted, "{event}");
            assert!(eval(scope, "retired").is_true(), "{event}");
        });
    }
}

#[test]
fn fault_injection_invalid_retained_handle_is_interrupted() {
    page(|scope| {
        let doc = object(scope, "document");
        let a = object(scope, "document.getElementById('a')");
        let b = object(scope, "document.getElementById('b')");
        host_touch(
            scope,
            doc,
            Start,
            &[point(a, 7, 3.)],
            notify_user_activation,
        )
        .unwrap();
        eval(scope, "document.getElementById('a').remove()");
        // A corrupt embedder wrapper retains the owner tag but names no node.
        let never_minted = v8::Integer::new_from_unsigned(scope, 1_000_000);
        a.set_internal_field(0, never_minted.into());
        assert_eq!(
            host_touch(scope, doc, Move, &[point(b, 7, 5.)], notify_user_activation).unwrap_err(),
            TouchError::Interrupted
        );
        assert_eq!(
            host_touch(scope, doc, End, &[point(b, 7, 5.)], notify_user_activation).unwrap_err(),
            TouchError::InvalidSequence
        );
    });
}

#[cfg(feature = "host-internals")]
#[test]
fn fault_injection_broken_or_retiring_host_factory_cannot_mint_trust() {
    fn retire(scope: &mut v8::PinScope, _: v8::FunctionCallbackArguments, _: v8::ReturnValue) {
        host_internals::retire_context(scope.get_current_context());
    }
    for source in [
        "()=>null",
        "()=>({})",
        "()=>{retire(); return new Event('pointerover')}",
    ] {
        page(|scope| {
            let d = object(scope, "document");
            let a = object(scope, "document.getElementById('a')");
            let context = scope.get_current_context();
            let global = context.global(scope);
            bind_method(scope, global, "retire", retire);
            eval(
                scope,
                "let seen=false;addEventListener('pointerover',()=>seen=true)",
            );
            let factory = v8::Local::<v8::Function>::try_from(eval(scope, source)).unwrap();
            context.set_slot(std::rc::Rc::new(pointer_events::TouchFactory(
                v8::Weak::new(scope, factory),
            )));
            assert_eq!(
                host_touch(scope, d, Start, &[point(a, 1, 1.)], notify_user_activation)
                    .unwrap_err(),
                TouchError::Interrupted
            );
            assert!(eval(scope, "!seen").is_true());
        });
    }
}

#[test]
fn two_contacts_one_tick_per_profile() {
    for spec in [false, true] {
        for end in [End, Cancel] {
            page(|scope| {
                if spec {
                    set_dom_conformance(scope, DomConformance::Spec);
                }
                let doc = object(scope, "document");
                let a = object(scope, "document.getElementById('a')");
                eval(
                    scope,
                    r#"
                    const rows=[];
                    for (const type of ['touchstart','touchmove','touchend','touchcancel'])
                        document.addEventListener(type,e=>rows.push([type,Array.from(e.changedTouches,t=>t.identifier),Array.from(e.touches,t=>t.identifier)]));
                "#,
                );
                for phase in [Start, Move, end] {
                    let x = if phase == Start { 20. } else { 90. };
                    let points = [point(a, 1, x), point(a, 2, x + 10.)];
                    let result =
                        host_touch(scope, doc, phase, &points, notify_user_activation).unwrap();
                    assert_eq!(result.pointer_ids, [2, 3]);
                    assert!(!result.click_dispatched);
                }
                let mut expected = if spec {
                    vec![serde_json::json!(["touchstart", [1, 2], [1, 2]])]
                } else {
                    vec![
                        serde_json::json!(["touchstart", [1], [1]]),
                        serde_json::json!(["touchstart", [2], [1, 2]]),
                    ]
                };
                expected.push(serde_json::json!(["touchmove", [1, 2], [1, 2]]));
                if end == Cancel {
                    expected.push(serde_json::json!(["touchcancel", [1, 2], []]));
                } else if spec {
                    expected.push(serde_json::json!(["touchend", [1, 2], []]));
                } else {
                    expected.push(serde_json::json!(["touchend", [1], [2]]));
                    expected.push(serde_json::json!(["touchend", [2], []]));
                }
                assert_eq!(
                    eval(scope, "JSON.stringify(rows)").to_rust_string_lossy(scope),
                    serde_json::to_string(&expected).unwrap()
                );
            });
        }
    }
}

#[test]
fn adoption_during_dispatch_interrupts_the_current_tick() {
    for name in [
        "pointerover",
        "pointerenter",
        "gotpointercapture",
        "lostpointercapture",
    ] {
        page(|scope| {
            let d = object(scope, "document");
            let a = object(scope, "document.getElementById('a')");
            let p = point(a, 1, 1.);
            eval(
                scope,
                &format!(
                    r#"
            const a=document.getElementById('a'), foreign=document.implementation.createHTMLDocument();
            let leaked=false, moved=false;
            for (const type of ['pointerenter','pointerdown','pointermove','pointerout','touchstart','touchend']) foreign.addEventListener(type,()=>leaked=true,true);
            a.addEventListener('{name}',()=>{{moved=true; foreign.body.append(a)}});
            "#
                ),
            );
            let mut result = host_touch(scope, d, Start, &[p], notify_user_activation);
            if result.is_ok() {
                result = host_touch(scope, d, End, &[p], notify_user_activation);
            }
            assert_eq!(result.unwrap_err(), TouchError::Interrupted, "{name}");
            assert!(eval(scope, "moved && !leaked").is_true(), "{name}");
        });
    }
}

#[test]
fn redirect_capture_removed_during_got_event_releases_on_document() {
    page(|scope| {
        let d = object(scope, "document");
        let a = object(scope, "document.getElementById('a')");
        let p = point(a, 1, 1.);
        eval(
            scope,
            r#"
            const a=document.getElementById('a'),b=document.getElementById('b'), seen=[];
            a.addEventListener('pointerdown',e=>b.setPointerCapture(e.pointerId));
            b.addEventListener('gotpointercapture',()=>{seen.push("got");b.remove()});
            document.addEventListener('lostpointercapture',e=>seen.push(e.target===document?'doc':e.target.id));
        "#,
        );
        for phase in [Start, Move, End] {
            host_touch(scope, d, phase, &[p], notify_user_activation).unwrap();
        }
        assert_eq!(
            eval(scope, "seen.join()").to_rust_string_lossy(scope),
            "got,doc"
        );
    });
}

#[test]
fn fault_injection_failed_active_or_changed_touch_construction_stops_before_touch_event() {
    for fail_at in [1, 2] {
        page(|scope| {
            let d = object(scope, "document");
            let a = object(scope, "document.getElementById('a')");
            let context = scope.get_current_context();
            let factory=v8::Local::<v8::Function>::try_from(eval(scope,&format!(r#"
                let count=0, seen=false;
                document.addEventListener('touchstart',()=>seen=true);
                (kind,type,init)=>kind===0?(++count==={fail_at}?null:new Touch(init)):new PointerEvent(type,init)
            "#))).unwrap();
            context.set_slot(std::rc::Rc::new(pointer_events::TouchFactory(
                v8::Weak::new(scope, factory),
            )));
            assert_eq!(
                host_touch(scope, d, Start, &[point(a, 1, 1.)], notify_user_activation)
                    .unwrap_err(),
                TouchError::Interrupted
            );
            assert!(eval(
                scope,
                "!seen && !document.getElementById('a').hasPointerCapture(2)"
            )
            .is_true());
        });
    }
}

#[test]
fn capture_argument_order_matches_chrome() {
    page(|scope| {
        let actual: Value = serde_json::from_str(
            &eval(
                scope,
                r#"
        const a=document.getElementById('a'),rows=[];
        for(const name of ['setPointerCapture','releasePointerCapture','hasPointerCapture']) {
           let reads=0;
           const bad={valueOf(){reads++;throw 42}};
           for(const [target,params] of [[{},[bad]],[a,[]],[a,[bad]]]) {
             try {a[name].apply(target,params)}catch(e){rows.push([name,e.name||e,reads])}
           }
        }
        JSON.stringify(rows)
        "#,
            )
            .to_rust_string_lossy(scope),
        )
        .unwrap();
        let control: Value =
            serde_json::from_str(include_str!("touch_device_chrome158.json")).unwrap();
        assert_eq!(actual, control["results"]["captureIdl"]);
    });
}
#[test]
fn trusted_mousedown_focus_order_matches_chrome() {
    fn focus(scope: &mut v8::PinScope, target: v8::Local<v8::Object>) {
        let hit = v8::Local::new(scope, target);
        let focus = v8::Local::<v8::Function>::try_from(eval(scope, "capturedFocus")).unwrap();
        focus.call(scope, hit.into(), &[]).unwrap();
    }
    for name in ["focus-input", "mousedown"] {
        page(|scope| {
            eval(
                scope,
                r#"document.body.innerHTML='<input id=a><input id=b>';
                const capturedFocus=HTMLElement.prototype.focus;
                document.getElementById('b').focus();
                document.getElementById('a').focus=()=>{throw Error('guest focus')}"#,
            );
            probe(scope, name);
            let d = object(scope, "document");
            let a = object(scope, "document.getElementById('a')");
            let p = TouchPoint {
                internal_hit: true,
                ..point(a, 7, 20.)
            };
            for phase in [Start, End] {
                super::host_touch(scope, d, phase, &[p], activate, focus).unwrap();
            }
            verify(scope, name);
            assert_eq!(
                eval(scope, "document.activeElement.id").to_rust_string_lossy(scope),
                if name == "mousedown" { "b" } else { "a" }
            );
        });
    }
}

#[test]
fn explicit_capture_can_replace_a_ua_internal_implicit_capture() {
    page(|scope| {
        let doc = object(scope, "document");
        let input = object(
            scope,
            "const field=document.body.appendChild(document.createElement('input'));field",
        );
        let p = TouchPoint {
            internal_hit: true,
            ..point(input, 7, 20.)
        };
        host_touch(scope, doc, Start, &[p], notify_user_activation).unwrap();
        assert!(eval(scope, "!field.hasPointerCapture(2)").is_true());
        assert!(eval(
            scope,
            "field.setPointerCapture(2);field.hasPointerCapture(2)"
        )
        .is_true());
        host_touch(scope, doc, Cancel, &[p], notify_user_activation).unwrap();
    });
}

#[cfg(feature = "host-internals")]
#[test]
fn retire_during_host_focus_suppresses_mouseup_and_click() {
    page(|scope| {
        let doc = object(scope, "document");
        let a = object(scope, "document.getElementById('a')");
        let p = point(a, 7, 20.);
        eval(scope,"let seen=false;for(const type of ['mouseup','click'])document.addEventListener(type,()=>seen=true)");
        host_touch(scope, doc, Start, &[p], notify_user_activation).unwrap();
        assert_eq!(
            super::host_touch(scope, doc, End, &[p], notify_user_activation, |s, _| {
                host_internals::retire_context(s.get_current_context())
            })
            .unwrap_err(),
            TouchError::Interrupted
        );
        assert!(eval(scope, "!seen").is_true());
    });
}

#[test]
fn fault_injection_focus_source_failure_interrupts_compatibility() {
    page(|scope| {
        let doc = object(scope, "document");
        let a = object(scope, "document.getElementById('a')");
        let p = point(a, 7, 20.);
        let context = scope.get_current_context();
        let factory = v8::Local::<v8::Function>::try_from(eval(
            scope,
            r#"
            let seen=false;
            document.addEventListener('click',()=>seen=true);
            (kind,type,init)=>kind===5?null:kind===0?new Touch(init):new PointerEvent(type,init)
        "#,
        ))
        .unwrap();
        context.set_slot(std::rc::Rc::new(pointer_events::TouchFactory(
            v8::Weak::new(scope, factory),
        )));
        host_touch(scope, doc, Start, &[p], notify_user_activation).unwrap();
        assert_eq!(
            host_touch(scope, doc, End, &[p], notify_user_activation).unwrap_err(),
            TouchError::Interrupted
        );
        assert!(eval(scope, "!seen").is_true());
    });
}

#[test]
fn chrome_touch_gate_disabled() {
    page(|scope| {
        let control: Value =
            serde_json::from_str(include_str!("touch_gate_chrome158.json")).unwrap();
        let probe = include_str!("touch_gate_probe.js");
        eval(scope, &format!("({probe})('disabled-before')"));
        let doc = object(scope, "document");
        let p = point(object(scope, "document.getElementById('a')"), 7, 50.);
        host_touch(scope, doc, Start, &[p], notify_user_activation).unwrap();
        let result = host_touch(scope, doc, End, &[p], notify_user_activation).unwrap();
        let actual: Value =
            serde_json::from_str(&eval(scope, "JSON.stringify(gate)").to_rust_string_lossy(scope))
                .unwrap();
        assert_eq!(actual, control["results"]["disabled-before"]);
        assert!(!result.click_dispatched);
    });
}

struct GatePolicy {
    backdrop: bool,
    resolve: &'static str,
    suppress: usize,
    hits: std::cell::Cell<usize>,
    pointer: &'static str,
}
impl GatePolicy {
    fn new() -> Self {
        Self {
            resolve: "square()",
            backdrop: false,
            suppress: 0,
            hits: std::cell::Cell::new(0),
            pointer: "true",
        }
    }
}
impl TouchPolicy for GatePolicy {
    fn compatibility_hit<'s>(
        &self,
        scope: &mut v8::PinScope<'s, '_>,
        document: v8::Local<'s, v8::Object>,
        original_hit: v8::Local<'s, v8::Object>,
        client: [f64; 2],
    ) -> Result<Option<v8::Local<'s, v8::Object>>, TouchError> {
        assert_eq!(document, object(scope, "document"));
        assert_eq!(original_hit, object(scope, "originalHit"));
        assert_eq!(
            client,
            if self.backdrop {
                [180., 180.]
            } else {
                [50., 50.]
            }
        );
        let n = self.hits.get() + 1;
        self.hits.set(n);
        if n == self.suppress {
            return Ok(None);
        }
        if self.resolve == "abort" {
            return Err(TouchError::Interrupted);
        }
        Ok(Some(object(scope, self.resolve)))
    }
    fn pointer_default<'s>(
        &self,
        scope: &mut v8::PinScope<'s, '_>,
        document: v8::Local<'s, v8::Object>,
        hit: v8::Local<'s, v8::Object>,
        client: [f64; 2],
        event: v8::Local<'s, v8::Object>,
    ) -> Result<(), TouchError> {
        assert_eq!(document, object(scope, "document"));
        assert_eq!(hit, object(scope, "originalHit"));
        assert_eq!(
            client,
            if self.backdrop {
                [180., 180.]
            } else {
                [50., 50.]
            }
        );
        assert_eq!(event, object(scope, "lastPointer"));
        assert!(eval(scope, "lastPointer.isTrusted&&lastPointer.eventPhase===0").is_true());
        light_dismiss(scope, event, self.backdrop);
        if self.pointer == "abort" {
            return Err(TouchError::Interrupted);
        }
        #[cfg(feature = "host-internals")]
        if self.pointer == "retire" {
            host_internals::retire_context(scope.get_current_context());
            return Ok(());
        }
        eval(scope, self.pointer);
        Ok(())
    }
}

fn gate_hit<'s>(scope: &mut v8::PinScope<'s, '_>, name: &str) -> TouchPoint<'s> {
    let probe = include_str!("touch_gate_probe.js");
    eval(scope, &format!("({probe})('{name}')"));
    let hit = object(
        scope,
        r#"
        const capturedFocus=HTMLElement.prototype.focus;
        let lastPointer;
        for(const name of ["pointerdown","pointerup"])document.addEventListener(name,e=>lastPointer=e,true);
        function square(){
          let el=document.getElementById("s")||document.getElementById("a");
          const sibling=document.getElementById("b");
          if(sibling&&(!el||el.hasAttribute("inert")))return sibling;
          for(let parent=el;parent;parent=parent.parentElement)if(parent.namespaceURI==='http://www.w3.org/1999/xhtml'&&parent.hasAttribute('inert'))el=parent.parentElement;
          return el;
        }
        const originalHit=square(); originalHit"#,
    );
    let mut point = point(hit, 7, 50.);
    point.client = [50., 50.];
    point
}
fn gate_focus(scope: &mut v8::PinScope, hit: v8::Local<v8::Object>) {
    let target = v8::Local::new(scope, hit);
    let h = handle_of(scope, target).unwrap();
    if with_tree(|t| t.local_name(h) == Some("button")).unwrap() {
        let focus = v8::Local::<v8::Function>::try_from(eval(scope, "capturedFocus")).unwrap();
        focus.call(scope, target.into(), &[]).unwrap();
    }
}
#[test]
fn chrome_touch_gate_all_controls() {
    use sha2::{Digest, Sha256};
    let control: Value = serde_json::from_str(include_str!("touch_gate_chrome158.json")).unwrap();
    assert_eq!(
        format!(
            "{:x}",
            Sha256::digest(include_bytes!("touch_gate_probe.js"))
        ),
        control["probeSha256"]
    );
    for (name, expected) in control["results"].as_object().unwrap() {
        page(|scope| {
            let doc = object(scope, "document");
            let p = gate_hit(scope, name);
            let policy = GatePolicy::new();
            for phase in [Start, End] {
                let r = host_touch_with_policy(
                    scope,
                    doc,
                    phase,
                    &[p],
                    notify_user_activation,
                    gate_focus,
                    &policy,
                )
                .unwrap();
                assert!(!r.touch_prevented);
                assert_eq!(
                    r.click_dispatched,
                    phase == End && expected.as_array().unwrap().iter().any(|e| e[0] == "click"),
                    "{name}"
                );
            }
            let actual: Value = serde_json::from_str(
                &eval(scope, "JSON.stringify(gate)").to_rust_string_lossy(scope),
            )
            .unwrap();
            assert_eq!(actual, *expected, "{name}");
        });
    }
}
#[test]
fn live_hit_callbacks_fail_closed_without_claiming_touch_prevention() {
    for phase in [1, 2, 3] {
        page(|scope| {
            let doc = object(scope, "document");
            let p = gate_hit(scope, "disabled-span");
            let policy = GatePolicy {
                suppress: phase,
                ..GatePolicy::new()
            };
            host_touch_with_policy(
                scope,
                doc,
                Start,
                &[p],
                notify_user_activation,
                gate_focus,
                &policy,
            )
            .unwrap();
            let r = host_touch_with_policy(
                scope,
                doc,
                End,
                &[p],
                notify_user_activation,
                gate_focus,
                &policy,
            )
            .unwrap();
            assert!(!r.click_dispatched && !r.touch_prevented);
            assert_eq!(policy.hits.get(), phase);
        });
    }
    for resolve in ["document","document.createElement('span')","document.implementation.createHTMLDocument().body","abort","document.body.appendChild(document.createElement('div')).attachShadow({mode:'closed'}).appendChild(document.createElement('span'))"]{
        page(|scope|{
            let doc=object(scope,"document");
            let p=gate_hit(scope,"disabled-span");
            let policy=GatePolicy{resolve,..GatePolicy::new()};
            host_touch_with_policy(scope,doc,Start,&[p],notify_user_activation,gate_focus,&policy).unwrap();
            let r=host_touch_with_policy(scope,doc,End,&[p],notify_user_activation,gate_focus,&policy);
            if matches!(resolve,"document"|"document.createElement('span')"){
                let r=r.unwrap();
                assert!(!r.click_dispatched && !r.touch_prevented);
            } else {
                assert_eq!(r.unwrap_err(),TouchError::Interrupted);
            }
        });
    }
}
#[test]
#[cfg(feature = "host-internals")]
fn pointer_default_allows_dom_reentry_and_interrupts_on_retirement_or_adoption() {
    for pointer in [
        "abort",
        "retire",
        "document.implementation.createHTMLDocument().adoptNode(originalHit)",
    ] {
        page(|scope| {
            let doc = object(scope, "document");
            let p = gate_hit(scope, "disabled-span");
            let policy = GatePolicy {
                pointer,
                ..GatePolicy::new()
            };
            assert_eq!(
                host_touch_with_policy(
                    scope,
                    doc,
                    Start,
                    &[p],
                    notify_user_activation,
                    gate_focus,
                    &policy
                )
                .unwrap_err(),
                TouchError::Interrupted
            );
        });
    }
}
#[test]
fn inert_initial_hit_rejected_and_fallback_checks_stale_hits() {
    for name in [
        "inert-before",
        "inert-touchend",
        "inert-mousedown",
        "disabled-click",
        "disabled-mouseup",
        "disabled-mousemove",
    ] {
        page(|scope| {
            let doc = object(scope, "document");
            let mut p = gate_hit(scope, name);
            p.tap_count = 2;
            if name == "inert-before" {
                p.hit = object(scope, "document.getElementById('a')");
                assert_eq!(
                    host_touch(scope, doc, Start, &[p], notify_user_activation).unwrap_err(),
                    TouchError::InvalidTarget
                );
                return;
            }
            eval(
                scope,
                "document.addEventListener('dblclick',e=>gate.push(['dblclick']),true)",
            );
            host_touch(scope, doc, Start, &[p], notify_user_activation).unwrap();
            let result = host_touch(scope, doc, End, &[p], notify_user_activation).unwrap();
            assert_eq!(result.click_dispatched, name == "disabled-click");
            assert!(!result.touch_prevented);
            assert!(eval(scope, "!gate.some(e=>e[0]==='dblclick')").is_true());
        });
    }
}

#[test]
fn disabled_boundary_is_private_to_the_host_dispatch() {
    page(|scope| {
        let doc = object(scope, "document");
        let p = gate_hit(scope, "disabled-inside");
        eval(scope,"const log=[];let retained;originalHit.addEventListener('click',e=>{retained=e;log.push(['child',e.isTrusted])});document.addEventListener('click',e=>log.push(['document',e.isTrusted]))");
        host_touch(scope, doc, Start, &[p], notify_user_activation).unwrap();
        host_touch(scope, doc, End, &[p], notify_user_activation).unwrap();
        assert_eq!(
            eval(
                scope,
                "originalHit.dispatchEvent(retained,true);JSON.stringify(log)"
            )
            .to_rust_string_lossy(scope),
            r#"[["child",true],["child",false],["document",false]]"#
        );
    });
}

#[test]
fn removed_release_target_does_not_click() {
    page(|scope| {
        let doc = object(scope, "document");
        let p = gate_hit(scope, "switch-mousedown");
        eval(
            scope,
            "document.getElementById('b').addEventListener('mouseup',e=>e.target.remove())",
        );
        let policy = GatePolicy::new();
        host_touch_with_policy(
            scope,
            doc,
            Start,
            &[p],
            notify_user_activation,
            gate_focus,
            &policy,
        )
        .unwrap();
        let r = host_touch_with_policy(
            scope,
            doc,
            End,
            &[p],
            notify_user_activation,
            gate_focus,
            &policy,
        )
        .unwrap();
        assert!(!r.click_dispatched && !r.touch_prevented);
    });
}

#[test]
fn modal_touch_hits_escape_inherited_but_not_explicit_inertness() {
    let control: Value = serde_json::from_str(include_str!("touch_modal_chrome158.json")).unwrap();
    for (name, expected) in control["results"].as_object().unwrap() {
        page(|scope| {
            let doc = object(scope, "document");
            eval(
                scope,
                &format!(
                    "document.body.innerHTML={};const scenario='{}';",
                    serde_json::to_string(
                        control["html"]
                            .as_str()
                            .unwrap()
                            .split_once("</style>")
                            .unwrap()
                            .1
                    )
                    .unwrap(),
                    name
                ),
            );
            eval(
                scope,
                r#"
                const a=document.getElementById('a'),d=document.getElementById('d'),outer=document.getElementById('outer'),inner=document.getElementById('inner');
                if(!['none','after-outer'].includes(scenario))outer.setAttribute('inert','');
                if(scenario==='button')a.setAttribute('inert','');
                if(scenario==='inner')inner.setAttribute('inert','');
                if(scenario==='self')d.setAttribute('inert','');
                if(scenario==='disabled')a.setAttribute('disabled','');
                if(scenario==='nonmodal')d.show();else d.showModal();
                if(scenario==='closed')d.close();
                const rows=[];
                let lastPointer;
                for(const name of 'pointerdown touchstart pointerup touchend mouseover mousemove mousedown mouseup click'.split(' '))document.addEventListener(name,e=>{
                    rows.push([e.type,e.target.id||e.target.localName,e.isTrusted]);
                    if(name==='pointerdown'||name==='pointerup')lastPointer=e;
                    if(name==='touchend'){
                        if(scenario==='after-close')d.close();
                        if(scenario==='after-inert')d.setAttribute('inert','');
                        if(scenario==='after-outer')outer.setAttribute('inert','');
                        if(scenario==='removed')d.remove();
                    }
                },{capture:true,passive:false});
                function square(){
                    if(!d.isConnected||!d.open||d.hasAttribute('inert')||scenario==='nonmodal')return document.documentElement;
                    if(inner.hasAttribute('inert')||scenario==='outside')return d;
                    return a.hasAttribute('inert')?inner:a;
                }
                const originalHit=square();
            "#,
            );
            let mut p = point(object(scope, "originalHit"), 7, 50.);
            let policy = GatePolicy {
                backdrop: name == "outside",
                ..GatePolicy::new()
            };
            p.client = if policy.backdrop {
                [180., 180.]
            } else {
                [50., 50.]
            };
            p.screen = p.client;
            p.page = p.client;
            for phase in [Start, End] {
                if phase == End && name == "release" {
                    eval(scope, "d.close()");
                }
                let result = host_touch_with_policy(
                    scope,
                    doc,
                    phase,
                    &[p],
                    notify_user_activation,
                    |_, _| {},
                    &policy,
                )
                .unwrap_or_else(|e| panic!("{name} {phase:?}: {e:?}"));
                assert!(!result.touch_prevented);
            }
            let actual: Value = serde_json::from_str(
                &eval(scope, "JSON.stringify(rows)").to_rust_string_lossy(scope),
            )
            .unwrap();
            assert_eq!(actual, expected["rows"], "{name}");
        });
    }
}
#[test]
fn raw_modal_touch_gate_uses_private_state_and_rechecks_at_release() {
    for phase in [
        "modal",
        "nonmodal",
        "self",
        "inner",
        "closed",
        "after-close",
        "after-inert",
    ] {
        page(|scope| {
            let doc = object(scope, "document");
            eval(scope, &format!("const which='{phase}'"));
            let hit = object(
                scope,
                r#"
                document.body.innerHTML='<section inert><dialog><div><button>hit</button></div></dialog></section>';
                const d=document.querySelector('dialog'),a=document.querySelector('button');
                if(which==='nonmodal')d.show();else d.showModal();
                if(which==='closed')d.close();
                if(which==='self')d.setAttribute('inert','');
                if(which==='inner')a.parentNode.setAttribute('inert','');
                a.addEventListener('touchend',()=>{
                    if(which==='after-close')d.close();
                    if(which==='after-inert')d.setAttribute('inert','');
                });
                let reads=0,clicks=0;a.addEventListener('click',()=>clicks++);
                d.matches=()=>{reads++;return true};
                a
            "#,
            );
            let p = point(hit, 7, 30.);
            let start = host_touch(scope, doc, Start, &[p], notify_user_activation);
            if matches!(phase, "modal" | "after-close" | "after-inert") {
                start.unwrap();
                let result = host_touch(scope, doc, End, &[p], notify_user_activation).unwrap();
                assert_eq!(result.click_dispatched, phase == "modal");
                assert!(!result.touch_prevented);
            } else {
                assert_eq!(start.unwrap_err(), TouchError::InvalidTarget);
            }
            assert!(eval(scope, "reads===0&&clicks===Number(which==='modal')").is_true());
        });
    }
}
