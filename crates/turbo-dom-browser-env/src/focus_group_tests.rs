use super::super::reference_target::probe_harness::{control, differences, run};
use super::{sequential_focus_navigation, SequentialFocusOrigin, SequentialFocusStep};

const PROBE: &str = include_str!("focus_group_probe.js");

/// The installed document's own `document` wrapper object.
fn document<'s>(scope: &mut v8::PinScope<'s, '_>) -> v8::Local<'s, v8::Object> {
    let global = scope.get_current_context().global(scope);
    let key = v8::String::new(scope, "document").unwrap();
    global
        .get(scope, key.into())
        .and_then(|value| value.to_object(scope))
        .unwrap()
}

/// Replay sequential-focus steps against the binding: `eval` steps run as global scripts (like CDP
/// Runtime.evaluate) and record their JSON completion value; a `Tab` key step applies the host
/// default action unless `canceled` (the embedder honors `preventDefault`). A top-level document
/// that runs off its own order wraps once (the embedder's wrap policy), reproducing the control.
fn run_focus_steps(steps: &serde_json::Value) -> serde_json::Value {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    assert!(crate::browser_env::set_computed_font_defaults(
        context, "Times", 16.0
    ));
    crate::browser_env::install_with_html_checked(
        scope,
        "<!doctype html><html><head></head><body></body></html>",
    );
    let mut results = Vec::new();
    for step in steps.as_array().unwrap() {
        if let Some(code) = step.get("eval").and_then(|code| code.as_str()) {
            v8::tc_scope!(let tc, scope);
            let source = v8::String::new(tc, code).unwrap();
            let value = v8::Script::compile(tc, source, None)
                .and_then(|script| script.run(tc))
                .unwrap_or_else(|| panic!("step threw: {code}"));
            let json = v8::json::stringify(tc, value)
                .unwrap()
                .to_rust_string_lossy(tc);
            results.push(serde_json::from_str::<serde_json::Value>(&json).unwrap());
            continue;
        }
        assert_eq!(step.get("key").and_then(|key| key.as_str()), Some("Tab"));
        if step.get("canceled").and_then(serde_json::Value::as_bool) == Some(true) {
            continue;
        }
        let backward = step.get("shift").and_then(serde_json::Value::as_bool) == Some(true);
        let document = document(scope);
        let mut origin = SequentialFocusOrigin::ActiveElement;
        // The top-level document is the only browsing context here: a LeaveDocument wraps once.
        for _ in 0..2 {
            match sequential_focus_navigation(scope, document, backward, origin) {
                SequentialFocusStep::LeaveDocument => {
                    origin = SequentialFocusOrigin::FrameEntry;
                }
                _ => break,
            }
        }
    }
    crate::browser_env::reset();
    serde_json::Value::Array(results)
}

/// Sequential keyboard focus navigation (Tab / Shift+Tab) replayed against a FROZEN headless
/// Chrome 158 control captured with scripts/focus-sequential-chrome-control.mjs (real CDP Tab /
/// Shift+Tab key events): positive/zero/negative tabindex ordering, disabled/hidden/inert skipping,
/// shadow-root scoped order (including intra-shadow moves whose composed focus events are trimmed),
/// a canceled keydown (no default), and focus-change / removal in a blur listener. Event order,
/// relatedTarget and the active-element chain all match.
#[test]
fn sequential_focus_matches_chrome_158() {
    use sha2::{Digest, Sha256};
    let steps = include_str!("focus_sequential_steps.json");
    let control: serde_json::Value =
        serde_json::from_str(include_str!("focus_sequential_chrome158.json")).unwrap();
    assert!(["Chrome/158.0.8127.107", "HeadlessChrome/158.0.8127.107"]
        .contains(&control["browser"].as_str().unwrap()));
    assert_eq!(
        control["stepsSha256"],
        format!("{:x}", Sha256::digest(steps.as_bytes()))
    );
    let actual = run_focus_steps(&serde_json::from_str(steps).unwrap());
    let mut out = Vec::new();
    differences("result", &actual, &control["result"], &mut out);
    assert!(out.is_empty(), "{}", out.join("\n"));
}

/// focusGroup/focusGroupStart reflection and trusted arrow/Home/End navigation among a
/// focusgroup's items (behaviors, axes, wrapping, direction, nesting, opt-out, consumers).
#[test]
fn focus_groups_match_chrome156() {
    let expected = control(include_str!("focus_group_chrome156.json"), PROBE);
    let actual = run(PROBE);
    let mut out = Vec::new();
    differences("result", &actual, &expected, &mut out);
    assert!(out.is_empty(), "{}", out.join("\n"));
}

/// Install `html`, pin the UA font, run `setup` as a page script, then give the body a
/// `document` wrapper and a scope; for the turbo-dom#605 host behavior tests.
fn with_focus_doc(
    html: &str,
    setup: &str,
    body: impl FnOnce(&mut v8::PinScope, v8::Local<v8::Object>),
) {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    assert!(crate::browser_env::set_computed_font_defaults(
        context, "Times", 16.0
    ));
    crate::browser_env::install_with_html_checked(scope, html);
    {
        v8::tc_scope!(let tc, scope);
        let source = v8::String::new(tc, setup).unwrap();
        v8::Script::compile(tc, source, None)
            .and_then(|script| script.run(tc))
            .unwrap_or_else(|| panic!("setup failed: {setup}"));
    }
    let document = document(scope);
    body(scope, document);
    crate::browser_env::reset();
}

/// The focused element's id (retargeted to the shadow host for `activeElement`), or "" for none.
fn active_id(scope: &mut v8::PinScope) -> String {
    let code = v8::String::new(
        scope,
        "document.activeElement?document.activeElement.id||document.activeElement.tagName:''",
    )
    .unwrap();
    v8::Script::compile(scope, code, None)
        .and_then(|script| script.run(scope))
        .unwrap()
        .to_rust_string_lossy(scope)
}

/// turbo-dom#605 real-V8 host coverage of the sequential-focus seam's outcome branches:
/// ownership rejection, empty order, frame-owner / top-of-order routing directives, frame-entry
/// origin, retargeting into a shadow tree, the already-focused no-op, and the stale-target
/// rejection when a blur listener moves focus or removes the target (never committing a stale node).
#[test]
fn sequential_focus_outcome_branches() {
    use SequentialFocusOrigin::{ActiveElement, FrameEntry};
    let fwd = false;
    let back = true;

    // A node that is not the document (an element), and a forged plain object, are rejected with
    // nothing changed.
    with_focus_doc("<button id=a>a</button>", "", |scope, _document| {
        let element = {
            let code = v8::String::new(scope, "document.getElementById('a')").unwrap();
            v8::Script::compile(scope, code, None)
                .unwrap()
                .run(scope)
                .unwrap()
                .to_object(scope)
                .unwrap()
        };
        assert!(matches!(
            sequential_focus_navigation(scope, element, fwd, ActiveElement),
            SequentialFocusStep::Rejected
        ));
        let forged = v8::Object::new(scope);
        assert!(matches!(
            sequential_focus_navigation(scope, forged, fwd, ActiveElement),
            SequentialFocusStep::Rejected
        ));
    });

    // A document with no focusable area leaves the document in either direction.
    with_focus_doc(
        "<p>text</p><div>only non-focusable</div>",
        "",
        |scope, doc| {
            assert!(matches!(
                sequential_focus_navigation(scope, doc, fwd, ActiveElement),
                SequentialFocusStep::LeaveDocument
            ));
            assert!(matches!(
                sequential_focus_navigation(scope, doc, back, FrameEntry),
                SequentialFocusStep::LeaveDocument
            ));
        },
    );

    // Forward entry focuses the first area; backward entry the last. FrameEntry ignores the
    // current focus (the embedder routed in from a parent frame).
    with_focus_doc(
        "<button id=a>a</button><button id=b>b</button><button id=c>c</button>",
        "",
        |scope, doc| {
            assert!(matches!(
                sequential_focus_navigation(scope, doc, fwd, FrameEntry),
                SequentialFocusStep::Focused(_)
            ));
            assert_eq!(active_id(scope), "a");
            assert!(matches!(
                sequential_focus_navigation(scope, doc, back, FrameEntry),
                SequentialFocusStep::Focused(_)
            ));
            assert_eq!(active_id(scope), "c");
            // From the last area forward, and the first area backward, the order is left.
            assert!(matches!(
                sequential_focus_navigation(scope, doc, fwd, ActiveElement),
                SequentialFocusStep::LeaveDocument
            ));
            assert_eq!(active_id(scope), "c");
            let first = v8::String::new(scope, "document.getElementById('a').focus()").unwrap();
            v8::Script::compile(scope, first, None).unwrap().run(scope);
            assert!(matches!(
                sequential_focus_navigation(scope, doc, back, ActiveElement),
                SequentialFocusStep::LeaveDocument
            ));
            assert_eq!(active_id(scope), "a");
        },
    );

    // A frame owner in the order is a routing directive, not a commit; focus is unchanged. Once
    // the embedder marks the iframe as the active area (focus in the child), the parent resumes
    // after it.
    with_focus_doc(
        "<button id=a>a</button><iframe id=f></iframe><button id=b>b</button>",
        "document.getElementById('a').focus();",
        |scope, doc| {
            match sequential_focus_navigation(scope, doc, fwd, ActiveElement) {
                SequentialFocusStep::EnterFrame(frame) => {
                    let id = v8::String::new(scope, "id").unwrap();
                    assert_eq!(
                        frame
                            .get(scope, id.into())
                            .unwrap()
                            .to_rust_string_lossy(scope),
                        "f"
                    );
                }
                other => panic!("expected EnterFrame, got {}", step_name(&other)),
            }
            assert_eq!(active_id(scope), "a");
            // The parent tracks the iframe as its active area while focus is in the child; Tab
            // resumes at the next area after the frame, Shift+Tab re-enters the frame.
            let focus_frame =
                v8::String::new(scope, "document.getElementById('f').focus()").unwrap();
            v8::Script::compile(scope, focus_frame, None)
                .unwrap()
                .run(scope);
            assert!(matches!(
                sequential_focus_navigation(scope, doc, fwd, ActiveElement),
                SequentialFocusStep::Focused(_)
            ));
            assert_eq!(active_id(scope), "b");
            // Shift+Tab from the area after the frame re-enters it (the embedder routes to the
            // child's last area); focus is unchanged by the directive.
            assert!(matches!(
                sequential_focus_navigation(scope, doc, back, ActiveElement),
                SequentialFocusStep::EnterFrame(_)
            ));
            assert_eq!(active_id(scope), "b");
            // Shift+Tab with the iframe itself marked active steps to the previous area.
            v8::Script::compile(scope, focus_frame, None)
                .unwrap()
                .run(scope);
            assert!(matches!(
                sequential_focus_navigation(scope, doc, back, ActiveElement),
                SequentialFocusStep::Focused(_)
            ));
            assert_eq!(active_id(scope), "a");
        },
    );

    // Retargeting: committing into a shadow tree makes the shadow element the focus; the public
    // activeElement is the host.
    with_focus_doc(
        "<div id=h></div>",
        "window.sr=document.getElementById('h').attachShadow({mode:'open'});sr.innerHTML='<button id=s>s</button>';",
        |scope, doc| {
            assert!(matches!(
                sequential_focus_navigation(scope, doc, fwd, FrameEntry),
                SequentialFocusStep::Focused(_)
            ));
            assert_eq!(active_id(scope), "h");
            let inner = v8::String::new(scope, "window.sr.activeElement.id").unwrap();
            let got = v8::Script::compile(scope, inner, None)
                .unwrap()
                .run(scope)
                .unwrap()
                .to_rust_string_lossy(scope);
            assert_eq!(got, "s");
        },
    );

    // The already-focused target is a no-op commit (no move, no events), reported as Focused.
    with_focus_doc(
        "<button id=a>a</button><button id=b tabindex=-1>b</button>",
        "document.getElementById('a').focus();window.n=0;document.addEventListener('focusin',()=>window.n++,true);",
        |scope, doc| {
            // 'a' is the only sequential area (b is tabindex=-1): a forward step resolves back to a.
            assert!(matches!(
                sequential_focus_navigation(scope, doc, fwd, ActiveElement),
                SequentialFocusStep::LeaveDocument
            ));
            // Re-entering from a frame resolves to 'a' again; already focused, so no focusin fires.
            assert!(matches!(
                sequential_focus_navigation(scope, doc, fwd, FrameEntry),
                SequentialFocusStep::Focused(_)
            ));
            let n = v8::String::new(scope, "window.n").unwrap();
            assert_eq!(
                v8::Script::compile(scope, n, None).unwrap().run(scope).unwrap().integer_value(scope),
                Some(0)
            );
        },
    );

    // A blur listener that moves focus elsewhere: the step is Rejected (its own target was not
    // committed), and the listener's focus stands — no stale commit overrides it.
    with_focus_doc(
        "<button id=a>a</button><button id=b>b</button><button id=c>c</button>",
        "document.getElementById('a').focus();document.getElementById('a').addEventListener('blur',()=>document.getElementById('c').focus(),{once:true});",
        |scope, doc| {
            assert!(matches!(
                sequential_focus_navigation(scope, doc, fwd, ActiveElement),
                SequentialFocusStep::Rejected
            ));
            assert_eq!(active_id(scope), "c");
        },
    );

    // A blur listener that removes the target: the target is stale, so nothing is committed
    // (Rejected) and focus falls to the document body.
    with_focus_doc(
        "<button id=a>a</button><button id=b>b</button>",
        "document.getElementById('a').focus();document.getElementById('a').addEventListener('blur',()=>document.getElementById('b').remove(),{once:true});",
        |scope, doc| {
            assert!(matches!(
                sequential_focus_navigation(scope, doc, fwd, ActiveElement),
                SequentialFocusStep::Rejected
            ));
            assert_eq!(active_id(scope), "BODY");
        },
    );
}

/// A short name for a step, for assertion messages.
fn step_name(step: &SequentialFocusStep) -> &'static str {
    match step {
        SequentialFocusStep::Focused(_) => "Focused",
        SequentialFocusStep::EnterFrame(_) => "EnterFrame",
        SequentialFocusStep::LeaveDocument => "LeaveDocument",
        SequentialFocusStep::Rejected => "Rejected",
    }
}

#[test]
fn step_name_labels_every_sequential_focus_step() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    let node = v8::Object::new(scope);
    assert_eq!(step_name(&SequentialFocusStep::Focused(node)), "Focused");
    assert_eq!(
        step_name(&SequentialFocusStep::EnterFrame(node)),
        "EnterFrame"
    );
    assert_eq!(
        step_name(&SequentialFocusStep::LeaveDocument),
        "LeaveDocument"
    );
    assert_eq!(step_name(&SequentialFocusStep::Rejected), "Rejected");
}

/// turbo-dom#194: the ARIA element references, DOMTokenList, focusgroup, referenceTarget and
/// interest-invoker members (and the trusted keydown / hover / Escape paths behind them) keep
/// working when the page replaces every configurable builtin, like Chrome 156.
#[test]
fn members_survive_page_patched_builtins() {
    let probe = include_str!("patched_builtins_members_probe.js");
    let expected = control(
        include_str!("patched_builtins_members_chrome156.json"),
        probe,
    );
    let actual = run(probe);
    let mut out = Vec::new();
    differences("result", &actual, &expected, &mut out);
    assert!(out.is_empty(), "{}", out.join("\n"));
}

/// turbo-dom#199: the captured-intrinsics rule, mechanically. With every configurable member of
/// every global constructor, prototype and namespace replaced, every interface member and
/// constructor reaches only the patched builtins Chrome 156 reaches (spec-observable argument
/// conversions); any other entry is engine JS calling a page-patchable builtin.
#[test]
fn every_member_avoids_page_patched_builtins() {
    let probe = include_str!("patched_builtins_sweep_probe.js");
    let expected = control(include_str!("patched_builtins_sweep_chrome156.json"), probe);
    let actual = run(probe);
    assert_eq!(
        actual["patched"], true,
        "the sweep patched and exercised too little"
    );
    assert_eq!(expected["patched"], true);
    // Chrome's entries are the spec-observable conversions; the binding may skip one of those
    // (it is not this rule's business), but every builtin it reaches must be one Chrome reaches.
    // A [PutForwards] setter's first step is Get(O, id): Chrome stops at that patched getter, so
    // what the forwarded set reaches after it is unobservable in Chrome.
    let forwards = |member: &str| {
        let name = member.rsplit('.').next().unwrap();
        expected["hits"][member].as_object().is_some_and(|chrome| {
            chrome.keys().any(|builtin| {
                builtin.starts_with("get ") && builtin.ends_with(&format!(".prototype.{name}"))
            })
        })
    };
    let mut out = Vec::new();
    for (member, reached) in actual["hits"].as_object().unwrap() {
        if forwards(member) {
            continue;
        }
        for builtin in reached.as_object().unwrap().keys() {
            if expected["hits"][member][builtin].is_null() {
                out.push(format!("{member} -> {builtin}"));
            }
        }
    }
    // The violations still open under #199 are listed; the list only shrinks.
    let known: std::collections::BTreeSet<&str> = include_str!("patched_builtins_sweep_known.txt")
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();
    let found: std::collections::BTreeSet<&str> = out.iter().map(String::as_str).collect();
    let new: Vec<_> = found.difference(&known).collect();
    let fixed: Vec<_> = known.difference(&found).collect();
    assert!(
        new.is_empty(),
        "engine JS reached page-patched builtins:\n{new:#?}"
    );
    assert!(
        fixed.is_empty(),
        "fixed; delete from patched_builtins_sweep_known.txt:\n{fixed:#?}"
    );
}

#[test]
fn offscreen_transfer_creates_backing_canvas_without_page_object_hooks() {
    let actual = run(r#"(() => {
      const canvas = document.createElement('canvas');
      canvas.width = 7; canvas.height = 9;
      const hasOwn = Object.prototype.hasOwnProperty;
      const setPrototype = Object.setPrototypeOf;
      let calls = 0;
      try {
        Object.prototype.hasOwnProperty = function(){ calls++; throw new Error('page hasOwnProperty'); };
        Object.setPrototypeOf = function(){ calls++; throw new Error('page setPrototypeOf'); };
        const offscreen = canvas.transferControlToOffscreen();
        return [calls, offscreen.width, offscreen.height, offscreen instanceof OffscreenCanvas];
      } finally {
        Object.prototype.hasOwnProperty = hasOwn;
        Object.setPrototypeOf = setPrototype;
      }
    })()"#);
    assert_eq!(actual, serde_json::json!([0, 7, 9, true]));
}

/// The FrozenArray<Element> reflection setters convert a non-object to a sequence by throwing,
/// like Chrome 156 (measured headless on localhost): a string is never iterated, so `''` no
/// longer clears the references and `'x'` reports the sequence conversion, not an element check.
/// Selection and value paths that moved onto captured natives keep Chrome's results.
#[test]
fn element_array_setters_reject_non_objects_like_chrome156() {
    let actual = run(r#"(() => {
      const e = document.createElement('div'), out = [];
      for (const v of ['x', '', 5]) { try { e.ariaControlsElements = v; out.push('ok'); } catch (x) { out.push(x.constructor.name + ':' + x.message); } }
      const s = document.createElement('select'); s.innerHTML = '<optgroup disabled><option>a</option></optgroup><option>b</option>'; out.push('sel:' + s.value + ':' + s.selectedIndex);
      const s2 = document.createElement('select'); s2.innerHTML = '<option disabled>a</option><option>b</option>'; out.push('sel2:' + s2.value);
      const i = document.createElement('input'); i.type = 'HIDDEN'; i.value = 'q'; out.push('hid:' + i.getAttribute('value') + ':' + i.value);
      return out.join('|');
    })()"#);
    let message = "TypeError:Failed to set the 'ariaControlsElements' property on 'Element': The provided value cannot be converted to a sequence.";
    assert_eq!(
        actual,
        serde_json::Value::String(format!(
            "{message}|{message}|{message}|sel:b:1|sel2:b|hid:q:q"
        ))
    );
}

#[test]
fn sequential_focus_rejects_a_non_document_target() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    // A bare object is not the current document node and owns no live tree: navigation is
    // rejected with nothing changed, instead of committing focus to a forged target.
    let stray = v8::Object::new(scope);
    assert!(matches!(
        sequential_focus_navigation(scope, stray, false, SequentialFocusOrigin::ActiveElement),
        SequentialFocusStep::Rejected
    ));
    crate::browser_env::reset();
}

#[test]
fn smil_mutations_do_not_read_patched_promise_species() {
    let actual = run(r#"(async()=>{
      const svg=document.createElementNS('http://www.w3.org/2000/svg','svg');
      document.body.appendChild(svg);
      svg.innerHTML='<rect><animate attributeName="x" from="0" to="10" dur="1s"/></rect>';
      await Promise.resolve();
      const descriptor=Object.getOwnPropertyDescriptor(Promise,Symbol.species);let hits=0,error='';
      try{Object.defineProperty(Promise,Symbol.species,{configurable:true,get(){hits++;return Promise;}});svg.innerHTML='<rect><animate attributeName="x" from="0" to="20" dur="1s"/></rect>';}catch(e){error=e.name}finally{Object.defineProperty(Promise,Symbol.species,descriptor)}
      return {hits,error};
    })()"#);
    assert_eq!(actual, serde_json::json!({"hits":0,"error":""}));
}

#[test]
fn sequential_focus_leaves_a_live_child_frame_and_blurs_its_leaf() {
    with_focus_doc(
        "<iframe id=f></iframe><button id=after>after</button>",
        "globalThis.child=document.getElementById('f').contentDocument;child.body.innerHTML='<input id=leaf>';globalThis.leaf=child.getElementById('leaf');globalThis.events=[];leaf.addEventListener('blur',()=>events.push('blur'));leaf.addEventListener('focusout',()=>events.push('focusout'));leaf.focus();",
        |scope, doc| {
            assert_eq!(active_id(scope), "f");
            assert!(matches!(sequential_focus_navigation(scope, doc, false, SequentialFocusOrigin::ActiveElement), SequentialFocusStep::Focused(_)));
            assert_eq!(active_id(scope), "after");
            let code = v8::String::new(scope, "JSON.stringify([events,child.activeElement===child.body])").unwrap();
            assert_eq!(v8::Script::compile(scope, code, None).unwrap().run(scope).unwrap().to_rust_string_lossy(scope), r#"[["blur","focusout"],true]"#);
        },
    );
}

#[test]
fn sequential_child_entry_revalidates_leaf_after_parent_blur_changes_owner() {
    with_focus_doc(
        "<input id=first><iframe id=f></iframe>",
        "globalThis.child=document.getElementById('f').contentDocument;child.body.innerHTML='<input id=leaf>';globalThis.leaf=child.getElementById('leaf');globalThis.other=document.implementation.createHTMLDocument('');globalThis.focused=0;leaf.addEventListener('focus',()=>focused++);document.getElementById('first').focus();document.getElementById('first').addEventListener('blur',()=>other.body.appendChild(other.adoptNode(leaf)),{once:true});",
        |scope, _| {
            let code = v8::String::new(scope, "child").unwrap();
            let child = v8::Script::compile(scope, code, None).unwrap().run(scope).unwrap().to_object(scope).unwrap();
            assert!(matches!(sequential_focus_navigation(scope, child, false, SequentialFocusOrigin::FrameEntry), SequentialFocusStep::Rejected));
            let code = v8::String::new(scope, "focused===0&&leaf.ownerDocument===other&&child.activeElement===child.body").unwrap();
            assert!(v8::Script::compile(scope, code, None).unwrap().run(scope).unwrap().is_true());
        },
    );
}

#[test]
fn sequential_child_entry_yields_to_focus_set_by_parent_blur_listener() {
    with_focus_doc(
        "<input id=first><input id=redirect><iframe id=f></iframe>",
        "globalThis.child=document.getElementById('f').contentDocument;child.body.innerHTML='<input id=leaf>';document.getElementById('first').focus();document.getElementById('first').addEventListener('blur',()=>document.getElementById('redirect').focus(),{once:true});",
        |scope, _| {
            let code = v8::String::new(scope, "child").unwrap();
            let child = v8::Script::compile(scope, code, None).unwrap().run(scope).unwrap().to_object(scope).unwrap();
            assert!(matches!(sequential_focus_navigation(scope, child, false, SequentialFocusOrigin::FrameEntry), SequentialFocusStep::Rejected));
            assert_eq!(active_id(scope), "redirect");
        },
    );
}
