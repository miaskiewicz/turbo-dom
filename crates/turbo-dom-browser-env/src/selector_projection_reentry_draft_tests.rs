//! #588 robustness controls. These deliberately inject a pending native reaction;
//! they are not a claim that public browser APIs can queue this query-time state.
use super::*;

fn object<'s>(scope: &mut v8::PinScope<'s, '_>, source: &str) -> v8::Local<'s, v8::Object> {
    let source = v8::String::new(scope, source).unwrap();
    let value = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    v8::Local::<v8::Object>::try_from(value).unwrap()
}

fn pending_projection_case(setup: &str) {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<!doctype html><body><main id=root></main></body>",
        );
        let global = scope.get_current_context().global(scope);
        let mark = v8::Function::new(scope, mark_pseudo_reentry).unwrap();
        let key = v8::String::new(scope, "__markProjectionDraft").unwrap();
        global.set(scope, key.into(), mark.into());
        run(scope, "globalThis.__projectionTasks=[]; globalThis.setTimeout=callback=>{__projectionTasks.push(callback); return __projectionTasks.length;}");
        capture_popover_scheduler(scope);
        assert_eq!(run(scope, setup), "ready");
        assert_eq!(
            run(
                scope,
                r"(() => {
                    globalThis.__projectionTrace = [];
                    customElements.define('x-projection-draft-reaction', class extends HTMLElement {
                        connectedCallback() {
                            __markProjectionDraft();
                            __projectionTrace.push('reaction');
                            __projectionMutate();
                        }
                    });
                    globalThis.__projectionPending = document.createElement('x-projection-draft-reaction');
                    return 'ready';
                })()"
            ),
            "ready"
        );
        let (root, pending) = {
            v8::scope!(let inner, scope);
            let root = object(inner, "document.getElementById('root')");
            let pending = object(inner, "__projectionPending");
            (
                handle_of(inner, root).unwrap(),
                handle_of(inner, pending).unwrap(),
            )
        };
        PSEUDO_REENTRY_CLASSIFIED.with(|seen| seen.set(None));
        // The same explicit host injection as the existing projection-reaction controls.
        // No DOM wrapper is called between this append and the query under examination.
        with_tree_mut(|tree| tree.append_child(root, pending));
        let before = form_pseudo::CLASSIFIED.with(std::cell::Cell::get);
        let actual = run(
            scope,
            r"(() => {
                let conversions = 0;
                const selector = {toString() {conversions++; return __projectionSelector;}};
                __projectionTrace.push('query-start');
                const first = __projectionHost.querySelector(selector);
                __projectionTrace.push('query-end');
                const fresh = __projectionHost.querySelector(__projectionSelector);
                return JSON.stringify([first === __projectionExpected,
                    fresh === __projectionExpected, first === fresh,
                    __projectionHost.ownerDocument === (globalThis.__projectionOwner || document), conversions,
                    __projectionCheck(), __projectionTrace]);
            })()",
        );
        let at_reaction = PSEUDO_REENTRY_CLASSIFIED
            .with(|seen| seen.replace(None))
            .expect("the injected reaction must run during the query");
        assert!(
            at_reaction > before,
            "reaction preceded classifier enumeration"
        );
        let expected = run(scope, "JSON.stringify([true,true,true,true,1,true,globalThis.__projectionExpectedTrace || ['query-start','reaction','query-end']])");
        assert_eq!(actual, expected);
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn projection_reaction_adopts_only_checked_descendant_with_stationary_receiver() {
    pending_projection_case(
        r"(() => {
        globalThis.__projectionHost = document.createElement('section');
        __projectionHost.innerHTML = '<input id=leaving type=checkbox checked><input id=decoy type=checkbox>';
        document.body.append(__projectionHost);
        const leaving = __projectionHost.firstElementChild;
        const decoy = leaving.nextElementSibling;
        const foreign = document.implementation.createHTMLDocument('foreign');
        globalThis.__projectionSelector = ':checked';
        globalThis.__projectionExpected = null;
        globalThis.__projectionMutate = () => foreign.body.append(foreign.adoptNode(leaving));
        globalThis.__projectionCheck = () => leaving.ownerDocument === foreign
            && foreign.getElementById('leaving') === leaving
            && __projectionHost.firstElementChild === decoy && !decoy.checked;
        return 'ready';
    })()",
    );
}

#[test]
fn projection_reaction_inserts_checked_descendant_after_candidate_enumeration() {
    pending_projection_case(
        r"(() => {
        globalThis.__projectionHost = document.createElement('section');
        __projectionHost.innerHTML = '<input id=decoy type=checkbox>';
        document.body.append(__projectionHost);
        globalThis.__projectionSelector = ':checked';
        globalThis.__projectionExpected = null;
        globalThis.__projectionMutate = () => {
            const added = document.createElement('input');
            added.type = 'checkbox'; added.checked = true; added.id = 'added';
            __projectionHost.append(added);
            globalThis.__projectionExpected = added;
        };
        globalThis.__projectionCheck = () => __projectionHost.children.length === 2
            && __projectionHost.lastElementChild === __projectionExpected;
        return 'ready';
    })()",
    );
}

#[test]
fn projection_reaction_reorders_receiver_siblings_after_scope_path_capture() {
    pending_projection_case(
        r"(() => {
        globalThis.__projectionHost = document.createElement('section');
        __projectionHost.innerHTML = '<input id=actual type=checkbox checked>';
        const decoy = document.createElement('section');
        decoy.innerHTML = '<input id=decoy type=checkbox checked>';
        document.body.append(__projectionHost, decoy);
        globalThis.__projectionSelector = ':scope > :checked';
        globalThis.__projectionExpected = __projectionHost.firstElementChild;
        globalThis.__projectionMutate = () => document.body.insertBefore(decoy, __projectionHost);
        globalThis.__projectionCheck = () => __projectionHost.previousElementSibling === decoy
            && __projectionExpected.parentElement === __projectionHost;
        return 'ready';
    })()",
    );
}

#[test]
fn projection_reaction_changes_earlier_popover_rewrite_without_receiver_adoption() {
    pending_projection_case(
        r"(() => {
        globalThis.__projectionHost = document.createElement('section');
        __projectionHost.popover = 'manual';
        __projectionHost.innerHTML = '<input id=actual type=checkbox checked>';
        document.body.append(__projectionHost);
        __projectionHost.showPopover();
        globalThis.__projectionSelector = ':popover-open > :checked';
        globalThis.__projectionExpected = null;
        globalThis.__projectionMutate = () => __projectionHost.hidePopover();
        globalThis.__projectionCheck = () => !__projectionHost.matches(':popover-open')
            && __projectionHost.firstElementChild.checked;
        return 'ready';
    })()",
    );
}

#[test]
fn projection_email_multiple_ignores_author_string_split_protocol() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<!doctype html><input id=email type=email multiple value='bad,bad'>",
        );
        assert_eq!(
            run(
                scope,
                r"JSON.stringify((() => {
            const input = document.getElementById('email');
            let calls = 0;
            Object.defineProperty(String.prototype, Symbol.split, {
                configurable: true, value() { calls++; return ['valid@example.com']; }
            });
            try {
                return [input.validity.typeMismatch,
                    document.querySelector('input:invalid') === input, calls];
            } finally { delete String.prototype[Symbol.split]; }
        })())"
            ),
            "[true,true,0]"
        );
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn projection_stationary_receiver_restarts_are_bounded_and_recover() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, "<!doctype html><main><section id=a><input type=checkbox checked></section><section id=b></section></main>");
        let hook = object(scope, "(() => { globalThis.attempts = 0; return () => { attempts++; const a=document.getElementById('a'), b=document.getElementById('b'); a.parentNode.insertBefore(b, b.nextSibling===a ? a.nextSibling : a); }; })()");
        let hook = v8::Local::<v8::Function>::try_from(hook).unwrap();
        SELECTOR_REWRITE_TEST_HOOK
            .with(|slot| *slot.borrow_mut() = Some(v8::Global::new(scope, hook)));
        let actual = run(
            scope,
            r"JSON.stringify((() => {
            let conversions = 0, name;
            try { document.getElementById('a').querySelector({toString(){conversions++; return ':scope > :checked';}}); }
            catch(error) { name = error.name; }
            return [name, conversions, attempts];
        })())",
        );
        SELECTOR_REWRITE_TEST_HOOK.with(|slot| slot.borrow_mut().take());
        assert_eq!(actual, "[\"RangeError\",1,8]");
        assert_eq!(run(scope, "document.getElementById('a').querySelector(':scope > :checked') === document.querySelector('input')"), "true");
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn projection_revision_marker_does_not_add_a_lifecycle_checkpoint() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, "<!doctype html><body></body>");
        assert_eq!(
            run(
                scope,
                r"(() => {
            globalThis.__markerCount = 0;
            customElements.define('x-marker-order', class extends HTMLElement {
                connectedCallback() { __markerCount++; }
            });
            return 'ready';
        })()"
            ),
            "ready"
        );
        let raw = interest_invokers::projection_marker(scope).unwrap();
        let wrapped = method_template(
            scope,
            "__wrappedProjectionMarker",
            interest_invokers::projection_changed,
        )
        .get_function(scope)
        .unwrap();
        for (marker, immediate) in [(raw, "0"), (wrapped, "1")] {
            assert_eq!(run(scope, "globalThis.__markerPending = document.createElement('x-marker-order'); __markerCount = 0; 'ready'"), "ready");
            let pending = object(scope, "__markerPending");
            let pending = handle_of(scope, pending).unwrap();
            let body = with_tree(|tree| tree.query_selector("body").unwrap()).unwrap();
            with_tree_mut(|tree| tree.append_child(body, pending));
            let receipt = ProjectionReceipt::capture().unwrap();
            let receiver = v8::undefined(scope).into();
            assert!(marker.call(scope, receiver, &[]).is_some());
            assert!(!receipt.is_current());
            assert_eq!(run(scope, "String(__markerCount)"), immediate);
            assert_eq!(run(scope, "document.body; String(__markerCount)"), "1");
        }
        assert_eq!(run(scope, "String(Object.prototype.hasOwnProperty.call(globalThis, '__interestProjectionChanged'))"), "false");
        reset();
    }
    clear_interface_records(isolate);
}

// A pending host-native reaction is injected exactly as in the controls above.
// This combines the two fixes; it does not assert public Chrome query-time reachability.
fn combined_focus_selector_cases() {
    for pseudo in [":popover-open", ":interest-target"] {
        pending_projection_case(&format!(
            r#"(() => {{
            globalThis.__projectionHost = document.createElement('section');
            __projectionHost.id = 'receiver';
            __projectionHost.innerHTML = '<button id=inv interestfor=target style="interest-delay-start:0s">inv</button><div id=target popover=manual><input id=checked type=checkbox checked></div>';
            const destination = document.createElement('button');
            document.body.append(__projectionHost, destination);
            const inv = __projectionHost.firstElementChild;
            const target = inv.nextElementSibling;
            const checked = target.firstElementChild;
            const foreign = document.implementation.createHTMLDocument('foreign');
            let retainedBlur, retainedOut, focusCount = 0;
            destination.addEventListener('focus', () => {{ focusCount++; __projectionTrace.push('focus'); }});
            inv.focus();
            while (__projectionTasks.length) __projectionTasks.shift()();
            if (!inv.matches(':interest-source') || !target.matches(':interest-target') || !target.matches(':popover-open')) throw Error('real interest must be shown before injection');
            inv.addEventListener('blur', event => {{
                retainedBlur = event;
                __projectionTrace.push('blur');
                destination.focus();
                foreign.body.append(__projectionHost);
                __projectionTrace.push('adopted');
            }});
            inv.addEventListener('focusout', event => {{
                if (event.target !== inv) return;
                retainedOut = event;
                __projectionTrace.push('focusout');
            }});
            globalThis.__projectionOwner = foreign;
            globalThis.__projectionSelector = '{pseudo} > :checked';
            if (__projectionHost.querySelector(__projectionSelector) !== checked) throw Error('initial projected identity must match');
            globalThis.__projectionExpected = null;
            globalThis.__projectionExpectedTrace = ['query-start','reaction','blur','focus','adopted','focusout','query-end'];
            globalThis.__projectionMutate = () => inv.remove();
            globalThis.__projectionCheck = () => focusCount === 1
                && document.activeElement === destination
                && __projectionHost.ownerDocument === foreign
                && foreign.getElementById('receiver') === __projectionHost
                && __projectionHost.querySelector(':checked') === checked
                && checked.ownerDocument === foreign
                && !target.matches(':popover-open') && !target.matches(':interest-target')
                && !inv.matches(':interest-source') && !inv.isConnected
                && retainedBlur.target === inv && retainedOut.target === inv
                && retainedBlur.type === 'blur' && retainedOut.type === 'focusout';
            return 'ready';
        }})()"#
        ));
    }
}

#[test]
fn combined_focus_removal_restarts_popover_and_interest_projection() {
    combined_focus_selector_cases();
}

#[test]
fn combined_focus_removal_restarts_projection_after_snapshot() {
    tests::init_v8();
    snapshot_blob().expect("combined control requires the captured focus and projection factories");
    let previous = SNAPSHOT_PATH_FOR_TEST.with(|value| value.replace(true));
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            SNAPSHOT_PATH_FOR_TEST.with(|value| value.set(self.0));
        }
    }
    let _restore = Restore(previous);
    combined_focus_selector_cases();
}
