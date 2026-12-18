//! Deterministic perf gates for the turbo-dom 0.7.0 browser-env perf items (operation
//! counters, never wall-clock time), each next to the correctness it must keep.
//!
//! - item 4: `selector_argument` parses each selector string once and skips the node-dependent
//!   rewrites for a selector without a `:`; rejected selectors keep Chrome's exact SyntaxError.
//! - item 5: wrapper owner tags are small integers (Smi), not BigInts; stale wrappers stay
//!   refused (`stale_nodes_tests`).
//! - item 6: `mutation_observers::flush` builds no record objects when nothing consumes them.
use super::*;
use crate::browser_env::crate_surface::harness_tests::thrown;

fn run(scope: &mut v8::PinScope, code: &str) -> String {
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(scope, code).unwrap();
    let value = v8::Script::compile(scope, source, None).and_then(|script| script.run(scope));
    let value = value.unwrap_or_else(|| panic!("threw {}", thrown(scope.exception(), scope)));
    value.to_rust_string_lossy(scope)
}

fn selector_work() -> (usize, usize) {
    SELECTOR_WORK.with(|work| (work.grammar_parses.get(), work.rewrites.get()))
}

#[cfg(feature = "fast-api-profile")]
#[test]
fn fast_timing_profile_aggregates_samples_and_respects_disabled_state() {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            FAST_TIMING.with(|timing| *timing.borrow_mut() = None);
        }
    }
    let _reset = Reset;
    FAST_TIMING.with(|timing| *timing.borrow_mut() = None);
    assert!(fast_timing_start().is_none());
    fast_timing_finish([1, 2, 3, 4, 5, 6]);
    fast_timing_conversion(Some(std::time::Instant::now()));
    FAST_TIMING.with(|timing| assert!(timing.borrow().is_none()));

    let mut phases = [7, 8, 9, 10, 11, 12];
    fast_timing_mark(&mut None, &mut phases, 2);
    assert_eq!(phases, [7, 8, 9, 10, 11, 12]);

    FAST_TIMING.with(|timing| *timing.borrow_mut() = Some(FastTiming::default()));
    assert!(fast_timing_start().is_some());
    let mut started = Some(std::time::Instant::now());
    let mut marked = [u128::MAX; 6];
    fast_timing_mark(&mut started, &mut marked, 2);
    assert_ne!(marked[2], u128::MAX);
    assert_eq!(&marked[..2], &[u128::MAX; 2]);
    assert_eq!(&marked[3..], &[u128::MAX; 3]);
    fast_timing_finish([1, 2, 3, 4, 5, 6]);
    fast_timing_finish([6, 5, 4, 3, 2, 1]);
    fast_timing_conversion(None);
    FAST_TIMING.with(|timing| timing.borrow_mut().as_mut().unwrap().conversion_ns = 7);
    let conversion = std::time::Instant::now()
        .checked_sub(std::time::Duration::from_secs(1))
        .unwrap();
    let before = conversion.elapsed().as_nanos();
    fast_timing_conversion(Some(conversion));
    let after = conversion.elapsed().as_nanos();
    FAST_TIMING.with(|timing| {
        let timing = timing.borrow();
        let timing = timing.as_ref().unwrap();
        assert_eq!(timing.calls, 2);
        assert_eq!(timing.phases_ns, [7; 6]);
        assert_eq!(timing.conversions, 1);
        assert!((7 + before..=7 + after).contains(&timing.conversion_ns));
    });
}

struct EpochGcProbe {
    document: v8::Weak<v8::Object>,
    node: v8::Weak<v8::Object>,
    observation: Option<(bool, bool)>,
    calls: usize,
}

thread_local! {
    static EPOCH_GC_PROBE: std::cell::RefCell<Option<EpochGcProbe>> = const { std::cell::RefCell::new(None) };
}

struct EpochGcProbeGuard;
impl Drop for EpochGcProbeGuard {
    fn drop(&mut self) {
        EPOCH_GC_PROBE.with(|state| {
            state.borrow_mut().take();
        });
    }
}

// This is installed directly as a V8 callback, without the DOM ownership wrapper.
fn force_epoch_gc(scope: &mut v8::PinScope, _: v8::FunctionCallbackArguments, _: v8::ReturnValue) {
    scope.low_memory_notification();
    EPOCH_GC_PROBE.with(|state| {
        if let Some(probe) = state.borrow_mut().as_mut() {
            probe.calls += 1;
            probe.observation = Some((!probe.document.is_empty(), !probe.node.is_empty()));
        }
    });
}

/// Producer-local entry inventory for #300. Run on the exact rebuilt engine with
/// `cargo test -p turbo-dom-browser-env fast_api_entry_profile -- --ignored --nocapture`.
/// Counts identify candidates; they are not a speedup or parity gate.
#[test]
#[ignore = "diagnostic native-entry inventory"]
fn fast_api_entry_profile() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<body><main id=root><p class=row data-x=1>x</p></main>",
        );
        PROFILE_NATIVE_ENTRIES.with(|entries| *entries.borrow_mut() = Some(HashMap::new()));
        let result = run(
            scope,
            r"(() => {
              const root = document.getElementById('root');
              const row = root.firstChild;
              let count = 0;
              for (let i = 0; i < 2000; i++) {
                count += row.hasAttribute('data-x') ? 1 : 0;
                count += row.matches('.row') ? 1 : 0;
                count += root.hasChildNodes() ? 1 : 0;
                count += row.nodeType;
                count += row.parentNode === root ? 1 : 0;
                count += document.querySelectorAll('.row').length;
              }
              return String(count);
            })()",
        );
        assert_eq!(result, "12000");
        let rows = take_native_entry_profile();
        assert!(!rows.is_empty());
        for (name, count) in rows.iter().take(20) {
            println!("{count}\t{name}");
        }
        reset();
    }
    clear_interface_records(isolate);
}

macro_rules! epoch_fast_controls {
    ($lifecycle:ident, $gc:ident, $computed:ident, $slow:ident, $overloads:ident, $args:ident, $calls:ident, $epoch:ident) => {
#[test]
fn $lifecycle() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, "<body><main id=root><p>x</p></main>");
        let global = scope.get_current_context().global(scope);
        let template = fast_method_template(
            scope,
            "__testFastCssomEpoch",
            $slow,
            &$overloads,
            $args.as_ptr(),
        );
        let function = template.get_function(scope).unwrap();
        let key = v8::String::new(scope, "__testFastCssomEpoch").unwrap();
        function.set_name(key);
        global.set(scope, key.into(), function.into());
        bind_method(scope, global, "__testSlowCssomEpoch", $slow);
        let before = $calls.with(std::cell::Cell::get);
        assert_eq!(
            run(
                scope,
                r"(() => {
                const epoch = globalThis.__testFastCssomEpoch;
                    if (epoch.name !== '__testFastCssomEpoch' || epoch.length !== 0 ||
                        Object.hasOwn(epoch, 'prototype') ||
                        !Function.prototype.toString.call(epoch).includes('[native code]')) {
                        throw new Error('fast method shape changed');
                    }
                    let rejected = false;
                    try { new epoch(); } catch (e) { rejected = e instanceof TypeError; }
                    if (!rejected) throw new Error('fast method accepted construction');
                globalThis.fastEpoch = () => epoch();
                %PrepareFunctionForOptimization(fastEpoch);
                fastEpoch();
                %OptimizeFunctionOnNextCall(fastEpoch);
                return String(Object.is(fastEpoch(), __testSlowCssomEpoch()));
            })()"
            ),
            "true"
        );
        assert!($calls.with(std::cell::Cell::get) > before);
        let before = $calls.with(std::cell::Cell::get);
        assert_eq!(
            run(
                scope,
                r"(() => {
                    function extra() { return __testFastCssomEpoch(globalThis); }
                    %PrepareFunctionForOptimization(extra); extra();
                    %OptimizeFunctionOnNextCall(extra);
                    return String(Object.is(extra(), __testSlowCssomEpoch(globalThis)));
                })()"
            ),
            "true"
        );
        assert_eq!($calls.with(std::cell::Cell::get), before);
        let original = $epoch.with(std::cell::Cell::get);
        $epoch.with(|epoch| epoch.set((1u64 << 53) + 1));
        assert_eq!(
            run(
                scope,
                "String(Object.is(fastEpoch(), __testSlowCssomEpoch()))"
            ),
            "true"
        );
        $epoch.with(|epoch| epoch.set(original));
        assert_eq!(
            run(scope, "globalThis.root = document.getElementById('root'); globalThis.records = []; new MutationObserver(r => records.push(...r)).observe(root, {childList:true}); 'ready'"),
            "ready"
        );
        let source = v8::String::new(scope, "root").unwrap();
        let root = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        let root = v8::Local::<v8::Object>::try_from(root).unwrap();
        let handle = handle_of(scope, root).unwrap();
        with_tree_mut(|tree| {
            let child = tree.create_element("span");
            tree.append_child(handle, child);
        });
        let before = $calls.with(std::cell::Cell::get);
        run(scope, "String(fastEpoch())");
        assert!($calls.with(std::cell::Cell::get) > before);
        scope.perform_microtask_checkpoint();
        assert_eq!(run(scope, "String(records.length)"), "1");
        assert_eq!(
            run(scope, "globalThis.connected = 0; customElements.define('x-fast-epoch', class extends HTMLElement { connectedCallback() { connected++; } }); globalThis.pendingCustom = document.createElement('x-fast-epoch'); 'ready'"),
            "ready"
        );
        let source = v8::String::new(scope, "pendingCustom").unwrap();
        let custom = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        let custom = v8::Local::<v8::Object>::try_from(custom).unwrap();
        let custom_handle = handle_of(scope, custom).unwrap();
        with_tree_mut(|tree| tree.append_child(handle, custom_handle));
        run(scope, "String(fastEpoch())");
        assert_eq!(run(scope, "String(connected)"), "1");
        assert_eq!(
            run(scope, "globalThis.video = document.createElement('video'); globalThis.pendingSource = document.createElement('source'); 'ready'"),
            "ready"
        );
        let source = v8::String::new(scope, "video").unwrap();
        let video = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        let video = v8::Local::<v8::Object>::try_from(video).unwrap();
        let video_handle = handle_of(scope, video).unwrap();
        let source = v8::String::new(scope, "pendingSource").unwrap();
        let child = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        let child = v8::Local::<v8::Object>::try_from(child).unwrap();
        let child_handle = handle_of(scope, child).unwrap();
        with_tree_mut(|tree| tree.append_child(video_handle, child_handle));
        run(scope, "String(fastEpoch())");
        assert_eq!(run(scope, "String(video.networkState)"), "3");
        for checkpoint in [
            "method:pinned",
            "method:called",
            "method:flushed",
            "method:reconciled",
        ] {
            v8::tc_scope!(let caught, scope);
            let before = $calls.with(std::cell::Cell::get);
            TERMINATE_AT.with(|at| at.set(Some((checkpoint, Some(false)))));
            let source = v8::String::new(caught, "fastEpoch()").unwrap();
            let result =
                v8::Script::compile(caught, source, None).and_then(|script| script.run(caught));
            assert!(result.is_none(), "{checkpoint}: optimized call completed");
            assert!(caught.has_terminated(), "{checkpoint}: no termination");
            assert!($calls.with(std::cell::Cell::get) > before);
            assert!(TERMINATE_AT.with(|at| at.replace(None)).is_none());
            caught.cancel_terminate_execution();
            caught.reset();
        }
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn $gc() {
    fn eval_object<'s>(
        scope: &mut v8::PinScope<'s, '_>,
        source: &str,
    ) -> v8::Local<'s, v8::Object> {
        let source = v8::String::new(scope, source).unwrap();
        let value = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        v8::Local::<v8::Object>::try_from(value).unwrap()
    }
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, "<body><main id=root></main>");
        let global = scope.get_current_context().global(scope);
        let template = fast_method_template(
            scope,
            "__testFastCssomEpoch",
            $slow,
            &$overloads,
            $args.as_ptr(),
        );
        let function = template.get_function(scope).unwrap();
        let key = v8::String::new(scope, "__testFastCssomEpoch").unwrap();
        function.set_name(key);
        global.set(scope, key.into(), function.into());
        bind_method(scope, global, "__testSlowCssomEpoch", $slow);
        let gc = v8::Function::new(scope, force_epoch_gc).unwrap();
        let key = v8::String::new(scope, "__testForceEpochGc").unwrap();
        global.set(scope, key.into(), gc.into());
        for (index, (name, call, expect_fast)) in [
            ("slow", "__testSlowCssomEpoch.call(receiver)", false),
            ("fast", "__testFastCssomEpoch.call(receiver)", true),
            (
                "extra argument",
                "__testFastCssomEpoch.call(receiver, __epochExtra)",
                false,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let setup = format!(
                r"(() => {{
                globalThis.__reactionCount = 0;
                globalThis.__converted = 0;
                globalThis.__epochExtra = {{ [Symbol.toPrimitive]() {{ __converted++; throw Error('converted'); }} }};
                customElements.define('x-epoch-gc-{index}', class extends HTMLElement {{
                    connectedCallback() {{
                        globalThis.__foreignNode = null;
                        __testForceEpochGc();
                        __reactionCount++;
                    }}
                }});
                globalThis.__pendingCustom = document.createElement('x-epoch-gc-{index}');
                (() => {{ const foreign = document.implementation.createHTMLDocument('foreign');
                    globalThis.__foreignNode = foreign.createElement('div');
                    __foreignNode.marker = 'owned'; }})();
                globalThis.__epochCall = function(receiver) {{ return {call}; }};
                %PrepareFunctionForOptimization(__epochCall);
                __epochCall(__foreignNode);
                %OptimizeFunctionOnNextCall(__epochCall);
                __epochCall(__foreignNode);
                return 'ready';
            }})()"
            );
            assert_eq!(run(scope, &setup), "ready", "{name}");
            let expected = run(scope, "String(__testSlowCssomEpoch.call(__foreignNode))");
            let (root_handle, custom_handle, probe) = {
                v8::scope!(let inner, scope);
                let root = eval_object(inner, "document.getElementById('root')");
                let custom = eval_object(inner, "__pendingCustom");
                let foreign = eval_object(inner, "__foreignNode");
                let document = eval_object(inner, "__foreignNode.ownerDocument");
                let owner = tagged_owner(inner, foreign).flatten().unwrap();
                assert_ne!(
                    owner,
                    DOM_ID.with(std::cell::Cell::get),
                    "{name}: receiver must belong to a different document"
                );
                (
                    handle_of(inner, root).unwrap(),
                    handle_of(inner, custom).unwrap(),
                    EpochGcProbe {
                        document: v8::Weak::new(inner, document),
                        node: v8::Weak::new(inner, foreign),
                        observation: None,
                        calls: 0,
                    },
                )
            };
            EPOCH_GC_PROBE.with(|state| *state.borrow_mut() = Some(probe));
            let _probe_guard = EpochGcProbeGuard;
            scope.low_memory_notification();
            EPOCH_GC_PROBE.with(|state| {
                let state = state.borrow();
                let probe = state.as_ref().unwrap();
                assert!(
                    !probe.document.is_empty(),
                    "{name}: foreign document lost while receiver is held"
                );
                assert!(
                    !probe.node.is_empty(),
                    "{name}: foreign receiver lost before call"
                );
            });
            with_tree_mut(|tree| tree.append_child(root_handle, custom_handle));
            let before = $calls.with(std::cell::Cell::get);
            {
                v8::scope!(let inner, scope);
                assert_eq!(
                    run(inner, "String(__epochCall(__foreignNode))"),
                    expected,
                    "{name}"
                );
            }
            let after = $calls.with(std::cell::Cell::get);
            if expect_fast {
                assert!(after > before, "{name}: optimized callback not used");
            } else {
                assert_eq!(after, before, "{name}: expected slow callback");
            }
            assert_eq!(
                run(scope, "[__reactionCount, __converted].join(',')"),
                "1,0",
                "{name}"
            );
            EPOCH_GC_PROBE.with(|state| {
                let state = state.borrow();
                let probe = state.as_ref().unwrap();
                assert_eq!(probe.calls, 1, "{name}: reaction did not force GC");
                assert_eq!(
                    probe.observation,
                    Some((true, true)),
                    "{name}: receiver or its owner was collected during GC"
                );
            });
            // Weak controls must clear once the reaction has dropped the last JS
            // receiver reference and this native call has returned.
            {
                v8::scope!(let inner, scope);
                flush_ownership(inner);
            }
            for _ in 0..3 {
                scope.low_memory_notification();
            }
            sweep_collected_documents();
            let probe = EPOCH_GC_PROBE.with(|state| state.borrow_mut().take().unwrap());
            assert!(
                probe.node.is_empty(),
                "{name}: node weak control stayed live"
            );
            assert!(
                probe.document.is_empty(),
                "{name}: document weak control stayed live"
            );
        }
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn $computed() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<style>main { color: red }</style><main id=root>x</main>",
        );
        let before = $calls.with(std::cell::Cell::get);
        assert_eq!(
            run(
                scope,
                r"(() => {
                const root = document.getElementById('root');
                const rule = document.styleSheets[0].cssRules[0];
                function read() { rule.style.color = 'red'; return getComputedStyle(root).color; }
                %PrepareFunctionForOptimization(read);
                for (let i = 0; i < 20000; i++) read();
                %OptimizeFunctionOnNextCall(read);
                return read();
            })()"
            ),
            "rgb(255, 0, 0)"
        );
        assert!(
            $calls.with(std::cell::Cell::get) > before,
            "computed-style calls never reached the optimized CSSOM epoch callback"
        );
        reset();
    }
    clear_interface_records(isolate);
}

    };
}

epoch_fast_controls!(
    optimized_cssom_epoch_matches_slow_and_preserves_callback_lifecycle,
    cssom_epoch_gc_preserves_foreign_owner_during_reactions,
    cssom_epoch_fast_call_is_used_by_computed_style,
    cssom_epoch,
    FAST_CSSOM_EPOCH_OVERLOADS,
    FAST_CSSOM_EPOCH_ARGS,
    FAST_CSSOM_EPOCH_CALLS,
    CSSOM_EPOCH
);
epoch_fast_controls!(
    optimized_style_state_epoch_matches_slow_and_preserves_callback_lifecycle,
    style_state_epoch_gc_preserves_foreign_owner_during_reactions,
    style_state_epoch_fast_call_is_used_by_computed_style,
    style_state_epoch,
    FAST_STYLE_STATE_EPOCH_OVERLOADS,
    FAST_STYLE_STATE_EPOCH_ARGS,
    FAST_STYLE_STATE_EPOCH_CALLS,
    STYLE_STATE_EPOCH
);
epoch_fast_controls!(
    optimized_cssom_structure_epoch_matches_slow_and_preserves_callback_lifecycle,
    cssom_structure_epoch_gc_preserves_foreign_owner_during_reactions,
    cssom_structure_epoch_fast_call_is_used_by_computed_style,
    cssom_structure_epoch,
    FAST_CSSOM_STRUCTURE_EPOCH_OVERLOADS,
    FAST_CSSOM_STRUCTURE_EPOCH_ARGS,
    FAST_CSSOM_STRUCTURE_EPOCH_CALLS,
    CSSOM_STRUCTURE_EPOCH
);

#[test]
fn optimized_has_child_nodes_uses_fast_api_and_preserves_brand_error() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, "<body><main id=root><p>x</p></main>");
        let before = FAST_HAS_CHILD_NODES_CALLS.load(std::sync::atomic::Ordering::Relaxed);
        let result = run(
            scope,
            r"(() => {
                const root = globalThis.oldRoot = document.getElementById('root');
                const call = globalThis.fastCall = x => x.hasChildNodes();
                %PrepareFunctionForOptimization(call);
                if (!call(root)) throw new Error('slow result');
                %OptimizeFunctionOnNextCall(call);
                if (!call(root)) throw new Error('fast result');
                let illegal = false;
                try { Node.prototype.hasChildNodes.call({}); }
                catch (e) { illegal = e instanceof TypeError && e.message === 'Illegal invocation'; }
                return String(illegal);
            })()",
        );
        assert_eq!(result, "true");
        assert!(
            FAST_HAS_CHILD_NODES_CALLS.load(std::sync::atomic::Ordering::Relaxed) > before,
            "optimized call did not enter the V8 fast callback"
        );
        assert_eq!(
            run(scope, "globalThis.records = []; new MutationObserver(r => records.push(...r)).observe(oldRoot, {childList: true}); 'ready'"),
            "ready"
        );
        let source = v8::String::new(scope, "oldRoot").unwrap();
        let root = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        let root = v8::Local::<v8::Object>::try_from(root).unwrap();
        let handle = handle_of(scope, root).unwrap();
        with_tree_mut(|tree| {
            let child = tree.create_element("span");
            tree.append_child(handle, child);
        });
        let fast_before = FAST_HAS_CHILD_NODES_CALLS.load(std::sync::atomic::Ordering::Relaxed);
        assert_eq!(run(scope, "String(fastCall(oldRoot))"), "true");
        assert!(
            FAST_HAS_CHILD_NODES_CALLS.load(std::sync::atomic::Ordering::Relaxed) > fast_before
        );
        scope.perform_microtask_checkpoint();
        assert_eq!(run(scope, "String(records.length)"), "1");
        assert_eq!(
            run(scope, "globalThis.connected = 0; customElements.define('x-fast', class extends HTMLElement { connectedCallback() { connected++; } }); globalThis.pendingCustom = document.createElement('x-fast'); 'ready'"),
            "ready"
        );
        let source = v8::String::new(scope, "pendingCustom").unwrap();
        let custom = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        let custom = v8::Local::<v8::Object>::try_from(custom).unwrap();
        let custom_handle = handle_of(scope, custom).unwrap();
        with_tree_mut(|tree| tree.append_child(handle, custom_handle));
        assert_eq!(run(scope, "String(fastCall(oldRoot))"), "true");
        assert_eq!(run(scope, "String(connected)"), "1");
        assert_eq!(
            run(scope, "globalThis.video = document.createElement('video'); document.body.appendChild(video); globalThis.pendingSource = document.createElement('source'); pendingSource.src = 'clip.mp4'; String(video.networkState)"),
            "0"
        );
        let source = v8::String::new(scope, "video").unwrap();
        let video = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        let video = v8::Local::<v8::Object>::try_from(video).unwrap();
        let video_handle = handle_of(scope, video).unwrap();
        let source = v8::String::new(scope, "pendingSource").unwrap();
        let media_source = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        let media_source = v8::Local::<v8::Object>::try_from(media_source).unwrap();
        let source_handle = handle_of(scope, media_source).unwrap();
        with_tree_mut(|tree| tree.append_child(video_handle, source_handle));
        assert_eq!(run(scope, "String(fastCall(oldRoot))"), "true");
        assert_eq!(run(scope, "String(video.networkState)"), "3");
        for checkpoint in [
            "method:pinned",
            "method:called",
            "method:flushed",
            "method:reconciled",
        ] {
            v8::tc_scope!(let caught, scope);
            let fast_before = FAST_HAS_CHILD_NODES_CALLS.load(std::sync::atomic::Ordering::Relaxed);
            TERMINATE_AT.with(|at| at.set(Some((checkpoint, Some(false)))));
            let source = v8::String::new(caught, "fastCall(oldRoot)").unwrap();
            let result =
                v8::Script::compile(caught, source, None).and_then(|script| script.run(caught));
            assert!(result.is_none(), "{checkpoint}: optimized call completed");
            assert!(caught.has_terminated(), "{checkpoint}: no termination");
            assert!(
                FAST_HAS_CHILD_NODES_CALLS.load(std::sync::atomic::Ordering::Relaxed) > fast_before,
                "{checkpoint}: fast callback was not invoked"
            );
            assert!(
                TERMINATE_AT.with(|at| at.replace(None)).is_none(),
                "{checkpoint}: optimized call skipped checkpoint"
            );
            caught.cancel_terminate_execution();
            caught.reset();
        }
        reset();
        crate::browser_env::install_with_html_checked(scope, "<body><main id=new></main>");
        assert_eq!(
            run(
                scope,
                "try { fastCall(oldRoot); 'missed'; } catch (e) { e.name + ': ' + e.message; }"
            ),
            "TypeError: Illegal invocation"
        );
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn optimized_has_attribute_preserves_name_and_conversion_semantics() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<body><main id=root data-x=1></main><svg id=vector></svg>",
        );
        let before = FAST_HAS_ATTRIBUTE_CALLS.load(std::sync::atomic::Ordering::Relaxed);
        assert_eq!(
            run(
                scope,
                r"(() => {
                const root = globalThis.oldAttributeRoot = document.getElementById('root');
                const vector = document.getElementById('vector');
                root.setAttribute('é', 'yes');
                root.setAttribute('dÉ', 'yes');
                vector.setAttribute('data-X', 'yes');
                vector.setAttribute('dÉ', 'yes');
                const call = globalThis.attributeCall = (node, name) => node.hasAttribute(name);
                %PrepareFunctionForOptimization(call);
                if (!call(root, 'data-x')) throw new Error('slow result');
                %OptimizeFunctionOnNextCall(call);
                if (!call(root, 'data-x')) throw new Error('fast result');
                const checks = [
                  call(root, 'DATA-X'), call(root, 'é'),
                  call(root, 'DÉ'), !call(vector, 'DÉ'), call(vector, 'dÉ'),
                  call(vector, 'data-X'), !call(vector, 'DATA-X'),
                ];
                const longName = 'D'.repeat(70);
                root.setAttribute(longName.toLowerCase(), 'yes');
                checks.push(call(root, longName));
                let wrong = false, missing = false, symbol = false, coerced = false;
                try { Element.prototype.hasAttribute.call({}, 'x'); }
                catch (e) { wrong = e instanceof TypeError && e.message === 'Illegal invocation'; }
                try { Element.prototype.hasAttribute.call(root); }
                catch (e) { missing = e instanceof TypeError; }
                try { call(root, Symbol('x')); }
                catch (e) { symbol = e instanceof TypeError; }
                coerced = call(root, {toString() { return 'data-x'; }});
                return String(checks.every(Boolean) && wrong && missing && symbol && coerced);
            })()"
            ),
            "true"
        );
        assert!(
            FAST_HAS_ATTRIBUTE_CALLS.load(std::sync::atomic::Ordering::Relaxed) > before,
            "optimized string call did not enter the hasAttribute fast callback"
        );
        // Literal strings avoid a cons-string representation forcing V8 onto the slow
        // overload; check each length separately so the counter proves fast entry.
        for length in [63, 64, 65] {
            let name = "D".repeat(length);
            let source = format!(
                "oldAttributeRoot.setAttribute('{}','yes'); %PrepareFunctionForOptimization(attributeCall); attributeCall(oldAttributeRoot,'{}'); %OptimizeFunctionOnNextCall(attributeCall); 'ready'",
                name.to_ascii_lowercase(), name
            );
            assert_eq!(run(scope, &source), "ready");
            let before = FAST_HAS_ATTRIBUTE_CALLS.load(std::sync::atomic::Ordering::Relaxed);
            let source = format!("attributeCall(oldAttributeRoot,'{name}')");
            assert_eq!(run(scope, &source), "true", "attribute length {length}");
            assert!(
                FAST_HAS_ATTRIBUTE_CALLS.load(std::sync::atomic::Ordering::Relaxed) > before,
                "attribute length {length} did not enter the fast callback"
            );
        }
        let before = FAST_HAS_ATTRIBUTE_CALLS.load(std::sync::atomic::Ordering::Relaxed);
        assert_eq!(run(scope, "attributeCall(oldAttributeRoot,'DÉ')"), "true");
        assert!(
            FAST_HAS_ATTRIBUTE_CALLS.load(std::sync::atomic::Ordering::Relaxed) > before,
            "Latin-1 name did not enter the hasAttribute fast callback"
        );
        reset();
        crate::browser_env::install_with_html_checked(scope, "<body><main id=new></main>");
        assert_eq!(
            run(scope, "try { attributeCall(oldAttributeRoot, 'data-x'); 'missed'; } catch (e) { e.name + ': ' + e.message; }"),
            "TypeError: Illegal invocation"
        );
        reset();
    }
    clear_interface_records(isolate);
}

#[cfg(feature = "host-internals")]
#[test]
fn clean_fast_reads_skip_empty_lifecycle_work() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<body><main id=root data-x=1><p>x</p></main>",
        );
        assert_eq!(
            run(
                scope,
                r"globalThis.root = document.getElementById('root');
            globalThis.cleanRead = node => node.hasAttribute('data-x');
            %PrepareFunctionForOptimization(cleanRead);
            cleanRead(root); cleanRead(root);
            %OptimizeFunctionOnNextCall(cleanRead);
            String(cleanRead(root))"
            ),
            "true"
        );
        let before = FAST_HAS_ATTRIBUTE_CALLS.load(std::sync::atomic::Ordering::Relaxed);
        sampler_diagnostics::begin(scope);
        assert_eq!(run(scope, "let cleanHits=0; for(let i=0;i<100;i++) cleanHits+=cleanRead(root); String(cleanHits)"), "100");
        let report = sampler_diagnostics::finish(scope);
        assert!(
            FAST_HAS_ATTRIBUTE_CALLS.load(std::sync::atomic::Ordering::Relaxed) >= before + 100
        );
        assert_eq!(
            report.flushes, 0,
            "clean fast reads still flush the lifecycle"
        );
        assert_eq!(run(scope, "globalThis.readRecords=[]; new MutationObserver(rows=>readRecords.push(...rows)).observe(root,{attributes:true}); String(cleanRead(root))"), "true");
        sampler_diagnostics::begin(scope);
        assert_eq!(run(scope, "String(cleanRead(root))"), "true");
        assert_eq!(sampler_diagnostics::finish(scope).flushes, 0);
        let root = clean_read_object(scope, "root");
        let handle = handle_of(scope, root).unwrap();
        with_tree_mut(|tree| tree.set_attribute(handle, "data-pending", "current"));
        form_checked_state::owner_changes();
        assert!(!fast_read_lifecycle::clean(scope));
        dom_ownership::reconcile_all(scope);
        form_checked_state::owner_changes();
        assert!(!fast_read_lifecycle::clean(scope));
        assert_eq!(run(scope, "String(cleanRead(root))"), "true");
        scope.perform_microtask_checkpoint();
        assert_eq!(
            run(scope, "readRecords.map(row=>row.attributeName).join(',')"),
            "data-pending"
        );
        assert!(fast_read_lifecycle::clean(scope));
        dom_ownership::pin_until_reconciled(scope, root);
        assert!(!dom_ownership::read_sweep_clean());
        assert_eq!(run(scope, "String(cleanRead(root))"), "true");
        assert!(dom_ownership::read_sweep_clean());
        // A watchdog interrupt becomes active when V8 observes a safepoint.
        {
            v8::tc_scope!(let interrupted, scope);
            interrupted.terminate_execution();
            let code = v8::String::new(interrupted, "0").unwrap();
            assert!(v8::Script::compile(interrupted, code, None)
                .and_then(|code| code.run(interrupted))
                .is_none());
            assert!(interrupted.is_execution_terminating());
            assert!(!fast_read_lifecycle::clean(interrupted));
            interrupted.cancel_terminate_execution();
            interrupted.reset();
        }
        reset();
    }
    clear_interface_records(isolate);
}

#[cfg(feature = "host-internals")]
fn clean_read_object<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    code: &str,
) -> v8::Local<'s, v8::Object> {
    let source = v8::String::new(scope, code).unwrap();
    let value = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    v8::Local::<v8::Object>::try_from(value).unwrap()
}

#[cfg(feature = "host-internals")]
fn prepare_clean_read(scope: &mut v8::PinScope) {
    assert_eq!(
        run(
            scope,
            r"globalThis.root = document.getElementById('root');
        globalThis.cleanRead = node => node.hasAttribute('data-x');
        %PrepareFunctionForOptimization(cleanRead); cleanRead(root); cleanRead(root);
        %OptimizeFunctionOnNextCall(cleanRead); String(cleanRead(root))"
        ),
        "true"
    );
    assert!(fast_read_lifecycle::clean(scope));
}

#[cfg(feature = "host-internals")]
#[test]
fn clean_fast_reads_keep_foreign_batches_and_adopted_receivers() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<body><main id=root data-x=1></main>",
        );
        prepare_clean_read(scope);
        assert_eq!(
            run(
                scope,
                r"globalThis.foreign = document.implementation.createHTMLDocument('foreign');
            globalThis.foreignNode = foreign.body; foreignNode.setAttribute('data-x','foreign');
            globalThis.foreignRecords = [];
            new MutationObserver(rows=>foreignRecords.push(...rows)).observe(foreignNode,{attributes:true});
            String(cleanRead(root))"
            ),
            "true"
        );
        let (owner, handle) = {
            let object = clean_read_object(scope, "foreignNode");
            (
                tagged_owner(scope, object).flatten().unwrap(),
                handle_of(scope, object).unwrap(),
            )
        };
        {
            let _owner = DomScope::enter(owner);
            with_tree_mut(|tree| tree.set_attribute(handle, "data-pending", "foreign"));
        }
        // A host can reconcile ownership before it dispatches mutation batches.
        dom_ownership::reconcile_all(scope);
        form_checked_state::owner_changes();
        assert!(!fast_read_lifecycle::clean(scope));
        sampler_diagnostics::begin(scope);
        assert_eq!(run(scope, "String(cleanRead(root))"), "true");
        let report = sampler_diagnostics::finish(scope);
        assert!(report.flushes >= 1);
        scope.perform_microtask_checkpoint();
        assert_eq!(
            run(
                scope,
                "foreignRecords.map(row=>row.attributeName).join(',')"
            ),
            "data-pending"
        );
        assert_eq!(
            run(
                scope,
                "document.adoptNode(foreignNode); String(cleanRead(foreignNode))"
            ),
            "true"
        );
        assert_eq!(
            run(scope, "String(foreignNode.ownerDocument===document)"),
            "true"
        );
        assert!(fast_read_lifecycle::clean(scope));
        sampler_diagnostics::begin(scope);
        assert_eq!(run(scope, "String(cleanRead(root))"), "true");
        assert_eq!(sampler_diagnostics::finish(scope).flushes, 0);
        reset();
        assert!(!fast_read_lifecycle::clean(scope));
    }
    clear_interface_records(isolate);
}

#[cfg(feature = "host-internals")]
fn settle_gc_after_read(scope: &mut v8::PinScope, epoch_before: u64) {
    if dom_ownership::GC_EPOCH.with(std::cell::Cell::get) != epoch_before {
        dom_ownership::reconcile_all(scope);
    }
}

#[cfg(feature = "host-internals")]
#[test]
fn clean_fast_reads_become_dirty_when_gc_runs_between_calls() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<body><main id=root data-x=1></main>",
        );
        prepare_clean_read(scope);
        let epoch = dom_ownership::GC_EPOCH.with(std::cell::Cell::get);
        scope.low_memory_notification();
        assert_ne!(dom_ownership::GC_EPOCH.with(std::cell::Cell::get), epoch);
        assert!(!dom_ownership::read_sweep_clean());
        assert!(!fast_read_lifecycle::clean(scope));
        settle_gc_after_read(scope, epoch);
        assert!(dom_ownership::read_sweep_clean());
        assert!(fast_read_lifecycle::clean(scope));
        reset();
    }
    clear_interface_records(isolate);
}

#[cfg(feature = "host-internals")]
#[test]
fn clean_fast_reads_keep_mutations_and_media_pending_after_gc_sweep() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<body><main id=root data-x=1></main>",
        );
        prepare_clean_read(scope);
        assert_eq!(run(scope, "globalThis.video=document.createElement('video'); globalThis.source=document.createElement('source'); source.src='clip.mp4'; String(video.networkState)"), "0");
        let video = clean_read_object(scope, "video");
        let source = clean_read_object(scope, "source");
        let video = handle_of(scope, video).unwrap();
        let source = handle_of(scope, source).unwrap();
        with_tree_mut(|tree| tree.append_child(video, source));
        assert_eq!(with_tree(Tree::has_pending_mutation_events), Some(true));
        let epoch = dom_ownership::GC_EPOCH.with(std::cell::Cell::get);
        scope.low_memory_notification();
        assert_ne!(dom_ownership::GC_EPOCH.with(std::cell::Cell::get), epoch);
        settle_gc_after_read(scope, epoch);
        assert_eq!(with_tree(Tree::has_pending_mutation_events), Some(true));
        assert!(!fast_read_lifecycle::clean(scope));

        mutation_observers::flush(scope);
        assert!(html_media::has_pending_steps());
        let epoch = dom_ownership::GC_EPOCH.with(std::cell::Cell::get);
        scope.low_memory_notification();
        assert_ne!(dom_ownership::GC_EPOCH.with(std::cell::Cell::get), epoch);
        settle_gc_after_read(scope, epoch);
        assert!(html_media::has_pending_steps());
        assert!(!fast_read_lifecycle::clean(scope));

        let epoch = dom_ownership::GC_EPOCH.with(std::cell::Cell::get);
        sampler_diagnostics::begin(scope);
        assert_eq!(run(scope, "String(cleanRead(root))"), "true");
        assert!(sampler_diagnostics::finish(scope).flushes >= 1);
        assert!(!html_media::has_pending_steps());
        assert_eq!(run(scope, "String(video.networkState)"), "3");
        settle_gc_after_read(scope, epoch);
        assert!(fast_read_lifecycle::clean(scope));
        reset();
    }
    clear_interface_records(isolate);
}

#[cfg(feature = "host-internals")]
#[test]
fn clean_fast_reads_do_not_skip_pending_media_or_nested_frames() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<body><main id=root data-x=1></main>",
        );
        prepare_clean_read(scope);
        assert_eq!(run(scope, "globalThis.video=document.createElement('video'); globalThis.source=document.createElement('source'); source.src='clip.mp4'; String(video.networkState)"), "0");
        let video = clean_read_object(scope, "video");
        let source = clean_read_object(scope, "source");
        let video = handle_of(scope, video).unwrap();
        let source = handle_of(scope, source).unwrap();
        with_tree_mut(|tree| tree.append_child(video, source));
        mutation_observers::flush(scope);
        dom_ownership::reconcile_all(scope);
        assert!(html_media::has_pending_steps());
        assert!(!fast_read_lifecycle::clean(scope));
        let epoch = dom_ownership::GC_EPOCH.with(std::cell::Cell::get);
        sampler_diagnostics::begin(scope);
        assert_eq!(run(scope, "String(cleanRead(root))"), "true");
        assert!(sampler_diagnostics::finish(scope).flushes >= 1);
        assert!(!html_media::has_pending_steps());
        assert_eq!(run(scope, "String(video.networkState)"), "3");
        // Compiling/stringifying the JS observations may run GC after the native epilogue.
        // Sweep only an observed epoch change; other pending work still fails the proof.
        settle_gc_after_read(scope, epoch);
        assert!(
            fast_read_lifecycle::clean(scope),
            "epoch={epoch}->{}, sweep={}, owners={}, media={}, reactions={}",
            dom_ownership::GC_EPOCH.with(std::cell::Cell::get),
            dom_ownership::read_sweep_clean(),
            form_checked_state::owners_scanned(),
            html_media::has_pending_steps(),
            custom_elements::has_reaction_frame(scope)
        );
        {
            let reactions = custom_elements::reactions(scope);
            assert!(!fast_read_lifecycle::clean(scope));
            sampler_diagnostics::begin(scope);
            assert_eq!(run(scope, "String(cleanRead(root))"), "true");
            assert_eq!(sampler_diagnostics::finish(scope).flushes, 1);
            reactions.flush(scope);
        }
        assert!(fast_read_lifecycle::clean(scope));
        reset();
    }
    clear_interface_records(isolate);
}

#[cfg(feature = "host-internals")]
#[test]
fn clean_fast_reads_regroup_radios_before_the_first_result() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, "<body><main id=root data-x=1></main><form id=f><input id=a type=radio name=r checked></form><form id=g><input id=b type=radio name=r checked></form>");
        prepare_clean_read(scope);
        assert_eq!(run(scope, "globalThis.a=document.getElementById('a'); globalThis.b=document.getElementById('b'); globalThis.g=document.getElementById('g'); String(a.checked && b.checked)"), "true");
        let a = clean_read_object(scope, "a");
        let b = clean_read_object(scope, "b");
        let g = clean_read_object(scope, "g");
        let a = handle_of(scope, a).unwrap();
        let b = handle_of(scope, b).unwrap();
        let g = handle_of(scope, g).unwrap();
        with_tree_mut(|tree| tree.append_child(g, a));
        dom_ownership::reconcile_all(scope);
        assert!(!form_checked_state::owners_scanned());
        assert!(form_checked_state::checked(a));
        assert!(form_checked_state::checked(b));
        assert_eq!(run(scope, "String(cleanRead(root))"), "true");
        assert!(form_checked_state::checked(a));
        assert!(!form_checked_state::checked(b));
        // Regrouping writes checkedness, so its new version needs one final scan.
        assert_eq!(run(scope, "String(cleanRead(root))"), "true");
        assert!(form_checked_state::owners_scanned());
        reset();
    }
    clear_interface_records(isolate);
}

#[cfg(feature = "host-internals")]
thread_local! {
    static CLEAN_READ_PROBE_MODE: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
    static CLEAN_READ_PROBE_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(feature = "host-internals")]
fn clean_read_body_probe(
    receiver: v8::Local<v8::Object>,
    options: &v8::fast_api::FastApiCallbackOptions,
) -> bool {
    CLEAN_READ_PROBE_CALLS.with(|calls| calls.set(calls.get() + 1));
    fast_dom_value(
        receiver,
        options,
        "clean_read_body_probe",
        false,
        |scope, _| {
            match CLEAN_READ_PROBE_MODE.with(std::cell::Cell::get) {
                1 => scope.low_memory_notification(),
                2 => attr_type_error(scope, "read probe error"),
                3 => {
                    scope.terminate_execution();
                    let code = v8::String::new(scope, "0").unwrap();
                    assert!(v8::Script::compile(scope, code, None)
                        .and_then(|code| code.run(scope))
                        .is_none());
                    // Cancel through a newer handler, retaining the fast caller's catch.
                    {
                        v8::tc_scope!(let nested, scope);
                        nested.cancel_terminate_execution();
                    }
                }
                _ => {}
            }
            true
        },
    )
}

#[cfg(feature = "host-internals")]
fn clean_read_body_slow(
    _: &mut v8::PinScope,
    _: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    rv.set_bool(true);
}

#[cfg(feature = "host-internals")]
static CLEAN_READ_BODY_OVERLOADS: StaticFastOverloads =
    StaticFastOverloads([v8::fast_api::CFunction::new(
        clean_read_body_probe as _,
        &FAST_HAS_CHILD_NODES_INFO.0,
    )]);

#[cfg(feature = "host-internals")]
#[test]
fn clean_fast_reads_recheck_gc_and_exceptions_from_the_body() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<body><main id=root data-x=1></main>",
        );
        prepare_clean_read(scope);
        let template = fast_method_template(
            scope,
            "__cleanBodyProbe",
            clean_read_body_slow,
            &CLEAN_READ_BODY_OVERLOADS,
            FAST_HAS_CHILD_NODES_ARGS.as_ptr(),
        );
        let function = template.get_function(scope).unwrap();
        let global = scope.get_current_context().global(scope);
        let key = v8::String::new(scope, "__cleanBodyProbe").unwrap();
        global.set(scope, key.into(), function.into());
        CLEAN_READ_PROBE_MODE.with(|mode| mode.set(0));
        assert_eq!(
            run(
                scope,
                r"globalThis.bodyProbe = () => __cleanBodyProbe.call(root);
            %PrepareFunctionForOptimization(bodyProbe); bodyProbe(); bodyProbe();
            %OptimizeFunctionOnNextCall(bodyProbe); String(bodyProbe())"
            ),
            "true"
        );
        assert!(fast_read_lifecycle::clean(scope));
        let before = CLEAN_READ_PROBE_CALLS.with(std::cell::Cell::get);
        let sweeps = dom_ownership::WORK.with(|work| work.sweeps.get());
        CLEAN_READ_PROBE_MODE.with(|mode| mode.set(1));
        sampler_diagnostics::begin(scope);
        assert_eq!(run(scope, "String(bodyProbe())"), "true");
        assert_eq!(
            CLEAN_READ_PROBE_CALLS.with(std::cell::Cell::get),
            before + 1
        );
        assert_eq!(sampler_diagnostics::finish(scope).flushes, 1);
        assert!(dom_ownership::WORK.with(|work| work.sweeps.get()) > sweeps);
        assert!(fast_read_lifecycle::clean(scope));
        CLEAN_READ_PROBE_MODE.with(|mode| mode.set(2));
        sampler_diagnostics::begin(scope);
        assert_eq!(
            run(
                scope,
                "try {bodyProbe(); 'missed'} catch(e) {e.name+': '+e.message}"
            ),
            "TypeError: read probe error"
        );
        assert_eq!(sampler_diagnostics::finish(scope).flushes, 1);
        CLEAN_READ_PROBE_MODE.with(|mode| mode.set(0));
        assert_eq!(run(scope, "String(bodyProbe())"), "true");
        assert_eq!(run(scope, "%PrepareFunctionForOptimization(bodyProbe); bodyProbe(); %OptimizeFunctionOnNextCall(bodyProbe); String(bodyProbe())"), "true");
        CLEAN_READ_PROBE_MODE.with(|mode| mode.set(3));
        let before = CLEAN_READ_PROBE_CALLS.with(std::cell::Cell::get);
        {
            v8::tc_scope!(let caught, scope);
            let code = v8::String::new(caught, "bodyProbe()").unwrap();
            let result = v8::Script::compile(caught, code, None).and_then(|code| code.run(caught));
            assert!(result.is_none());
            assert!(caught.has_terminated());
            assert_eq!(
                CLEAN_READ_PROBE_CALLS.with(std::cell::Cell::get),
                before + 1
            );
            caught.cancel_terminate_execution();
            caught.reset();
        }
        CLEAN_READ_PROBE_MODE.with(|mode| mode.set(0));
        reset();
    }
    clear_interface_records(isolate);
}

#[cfg(feature = "host-internals")]
#[test]
fn clean_fast_reads_keep_foreign_radio_owners_on_the_full_boundary() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<body><main id=root data-x=1></main>",
        );
        prepare_clean_read(scope);
        assert_eq!(
            run(
                scope,
                r"globalThis.foreign=document.implementation.createHTMLDocument('radios');
            foreign.body.innerHTML='<form id=f><input id=a type=radio name=r data-x=1 checked></form><form id=g><input id=b type=radio name=r checked></form>';
            globalThis.foreignA=foreign.getElementById('a'); globalThis.foreignB=foreign.getElementById('b');
            globalThis.foreignG=foreign.getElementById('g'); String(foreignA.checked && foreignB.checked)"
            ),
            "true"
        );
        let a = clean_read_object(scope, "foreignA");
        let b = clean_read_object(scope, "foreignB");
        let g = clean_read_object(scope, "foreignG");
        let owner = tagged_owner(scope, a).flatten().unwrap();
        let a = handle_of(scope, a).unwrap();
        let b = handle_of(scope, b).unwrap();
        let g = handle_of(scope, g).unwrap();
        {
            let _owner = DomScope::enter(owner);
            form_checked_state::owner_changes();
            with_tree_mut(|tree| tree.append_child(g, a));
            assert!(!form_checked_state::owners_scanned());
        }
        dom_ownership::reconcile_all(scope);
        form_checked_state::owner_changes();
        assert!(form_checked_state::owners_scanned());
        assert!(!fast_read_lifecycle::clean(scope));
        sampler_diagnostics::begin(scope);
        assert_eq!(run(scope, "String(cleanRead(foreignA))"), "true");
        assert_eq!(sampler_diagnostics::finish(scope).flushes, 1);
        // Both existing fast and slow boundaries flush the caller document.
        // Selecting the foreign owner makes its stale radio scan actionable.
        {
            let _owner = DomScope::enter(owner);
            assert_eq!(run(scope, "String(cleanRead(foreignA))"), "true");
            assert!(form_checked_state::checked(a));
            assert!(!form_checked_state::checked(b));
            assert_eq!(run(scope, "String(cleanRead(foreignA))"), "true");
            assert!(form_checked_state::owners_scanned());
        }
        reset();
    }
    clear_interface_records(isolate);
}

#[cfg(feature = "host-internals")]
#[test]
fn clean_fast_reads_keep_deferred_large_tree_owners_pending() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<body><main id=root data-x=1></main>",
        );
        prepare_clean_read(scope);
        assert_eq!(run(scope, "globalThis.heldNodes=[]; for(let i=0;i<300;i++) heldNodes.push(document.createElement('i')); String(cleanRead(root))"), "true");
        flush_ownership(scope);
        assert!(fast_read_lifecycle::clean(scope));
        let root = clean_read_object(scope, "root");
        let handle = handle_of(scope, root).unwrap();
        let owners = dom_ownership::pin_callback_owners(scope, root, std::iter::empty());
        with_tree_mut(|tree| tree.set_attribute(handle, "data-pending", "deferred"));
        dom_ownership::reconcile_after_call(scope, &owners);
        assert!(!dom_ownership::read_sweep_clean());
        sampler_diagnostics::begin(scope);
        assert_eq!(run(scope, "String(cleanRead(root))"), "true");
        assert_eq!(sampler_diagnostics::finish(scope).flushes, 1);
        flush_ownership(scope);
        assert!(fast_read_lifecycle::clean(scope));
        sampler_diagnostics::begin(scope);
        assert_eq!(run(scope, "String(cleanRead(root))"), "true");
        assert_eq!(sampler_diagnostics::finish(scope).flushes, 0);
        reset();
    }
    clear_interface_records(isolate);
}

/// Opt-in ABBA measurement. Counts include the current document.
#[test]
#[ignore = "manual clean-read scaling measurement"]
fn fast_api_clean_many_document_benchmark() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    for documents in [1, 8, 32] {
        {
            v8::scope!(let scope, isolate);
            let context = v8::Context::new(scope, Default::default());
            let scope = &mut v8::ContextScope::new(scope, context);
            crate::browser_env::install_with_html_checked(
                scope,
                "<body><main id=root data-x=1></main>",
            );
            let prototype = {
                let code = v8::String::new(scope, "Element.prototype").unwrap();
                let value = v8::Script::compile(scope, code, None)
                    .unwrap()
                    .run(scope)
                    .unwrap();
                v8::Local::<v8::Object>::try_from(value).unwrap()
            };
            bind_method(scope, prototype, "slowHasAttribute", el_has_attribute);
            assert_eq!(
                run(
                    scope,
                    &format!(
                        r"globalThis.foreignDocs=[];
                for(let i=1;i<{documents};i++) foreignDocs.push(document.implementation.createHTMLDocument('bench'));
                globalThis.root=document.getElementById('root');
                globalThis.fastAttr = node=>node.hasAttribute('data-x');
                globalThis.slowAttr = node=>node.slowHasAttribute('data-x');
                %PrepareFunctionForOptimization(fastAttr); %PrepareFunctionForOptimization(slowAttr);
                fastAttr(root); slowAttr(root);
                %OptimizeFunctionOnNextCall(fastAttr); %OptimizeFunctionOnNextCall(slowAttr);
                for(let i=0;i<1000;i++) {{ fastAttr(root); slowAttr(root); }}
                String(fastAttr(root)&&slowAttr(root))"
                    )
                ),
                "true"
            );
            assert!(fast_read_lifecycle::clean(scope));
            let before = FAST_HAS_ATTRIBUTE_CALLS.load(std::sync::atomic::Ordering::Relaxed);
            for pair in 0..7 {
                for (round, (label, function)) in [
                    ("fast", "fastAttr"),
                    ("slow", "slowAttr"),
                    ("slow", "slowAttr"),
                    ("fast", "fastAttr"),
                ]
                .into_iter()
                .enumerate()
                {
                    let code = format!("(()=>{{let n=0;for(let i=0;i<100000;i++) n+={function}(root);return String(n)}})()");
                    let start = std::time::Instant::now();
                    assert_eq!(run(scope, &code), "100000");
                    println!(
                        "clean-read\t{documents}\t{pair}\t{round}\t{label}\t{}",
                        start.elapsed().as_nanos()
                    );
                }
            }
            assert!(FAST_HAS_ATTRIBUTE_CALLS.load(std::sync::atomic::Ordering::Relaxed) > before);
            reset();
        }
        clear_interface_records(isolate);
    }
}

/// Paired same-isolate diagnostic. The slow control uses the same ownership
/// callback and prototype lookup as the public method, without a fast overload.
#[test]
#[ignore = "manual paired V8 fast-call measurement"]
fn fast_api_has_child_nodes_benchmark() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, "<body><main id=root><p>x</p></main>");
        let source = v8::String::new(scope, "Node.prototype").unwrap();
        let prototype = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        let prototype = v8::Local::<v8::Object>::try_from(prototype).unwrap();
        bind_method(scope, prototype, "slowHasChildNodes", el_has_child_nodes);
        assert_eq!(
            run(
                scope,
                r"globalThis.root = document.getElementById('root');
                   globalThis.fast = x => x.hasChildNodes();
                   globalThis.slow = x => x.slowHasChildNodes();
                   %PrepareFunctionForOptimization(fast);
                   %PrepareFunctionForOptimization(slow);
                   fast(root); slow(root);
                   %OptimizeFunctionOnNextCall(fast);
                   %OptimizeFunctionOnNextCall(slow);
                   String(Number(fast(root)) + Number(slow(root)))"
            ),
            "2"
        );
        let before = FAST_HAS_CHILD_NODES_CALLS.load(std::sync::atomic::Ordering::Relaxed);
        for (label, function) in [
            ("fast", "fast"),
            ("slow", "slow"),
            ("slow", "slow"),
            ("fast", "fast"),
        ] {
            let source = format!(
                "(() => {{ let total = 0; for (let i = 0; i < 500000; i++) total += {function}(root); return String(total); }})()"
            );
            let start = std::time::Instant::now();
            assert_eq!(run(scope, &source), "500000");
            println!("{label}\t{:?}", start.elapsed());
        }
        assert!(FAST_HAS_CHILD_NODES_CALLS.load(std::sync::atomic::Ordering::Relaxed) > before);
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
#[ignore = "manual paired V8 one-byte attribute measurement"]
fn fast_api_has_attribute_benchmark() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<body><main id=root data-x=1></main>",
        );
        let source = v8::String::new(scope, "Element.prototype").unwrap();
        let prototype = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        let prototype = v8::Local::<v8::Object>::try_from(prototype).unwrap();
        bind_method(scope, prototype, "slowHasAttribute", el_has_attribute);
        assert_eq!(
            run(
                scope,
                r"globalThis.root = document.getElementById('root');
                globalThis.fastAttr = x => x.hasAttribute('data-x');
                globalThis.slowAttr = x => x.slowHasAttribute('data-x');
                %PrepareFunctionForOptimization(fastAttr);
                %PrepareFunctionForOptimization(slowAttr);
                fastAttr(root); slowAttr(root);
                %OptimizeFunctionOnNextCall(fastAttr);
                %OptimizeFunctionOnNextCall(slowAttr);
                String(Number(fastAttr(root)) + Number(slowAttr(root)))"
            ),
            "2"
        );
        let before = FAST_HAS_ATTRIBUTE_CALLS.load(std::sync::atomic::Ordering::Relaxed);
        for (label, function) in [
            ("fast", "fastAttr"),
            ("slow", "slowAttr"),
            ("slow", "slowAttr"),
            ("fast", "fastAttr"),
        ] {
            let source = format!(
                "(() => {{ let total = 0; for (let i = 0; i < 500000; i++) total += {function}(root); return String(total); }})()"
            );
            let start = std::time::Instant::now();
            assert_eq!(run(scope, &source), "500000");
            println!("{label}\t{:?}", start.elapsed());
        }
        assert!(FAST_HAS_ATTRIBUTE_CALLS.load(std::sync::atomic::Ordering::Relaxed) > before);
        reset();
    }
    clear_interface_records(isolate);
}

#[cfg(feature = "fast-api-profile")]
#[test]
#[ignore = "manual lifecycle and string-conversion profile"]
fn fast_api_lifecycle_profile() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<body><main id=root data-x=1><p>x</p></main>",
        );
        assert_eq!(
            run(
                scope,
                "globalThis.root = document.getElementById('root'); 'ready'"
            ),
            "ready"
        );
        FAST_TIMING.with(|timing| *timing.borrow_mut() = Some(FastTiming::default()));
        assert_eq!(
            run(scope, "(() => { let n=0; for (let i=0;i<100000;i++) n += root.hasAttribute('data-x'); return String(n); })()"),
            "100000"
        );
        let timing = FAST_TIMING.with(|timing| timing.borrow_mut().take().unwrap());
        println!(
            "hasAttribute callbacks={} conversions={} phases_ns={:?} conversion_ns={}",
            timing.calls, timing.conversions, timing.phases_ns, timing.conversion_ns
        );
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn a_repeated_selector_is_parsed_once_and_plain_selectors_skip_the_rewrites() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<body><form><input class=field name=a><input class=field name=b required></form>",
        );
        let (parses, rewrites) = selector_work();
        let found = run(
            scope,
            "let n = 0; for (let i = 0; i < 200; i++) { n += document.querySelectorAll('form input.field').length; \
             n += document.querySelector('input[name=b]') ? 1 : 0; } String(n)",
        );
        assert_eq!(found, "600");
        let (after_parses, after_rewrites) = selector_work();
        assert_eq!(
            after_parses - parses,
            2,
            "one grammar parse per distinct selector"
        );
        assert_eq!(
            after_rewrites - rewrites,
            0,
            "no rewrite pass without a ':'"
        );
        // A pseudo-class still reaches the node-dependent rewrites, on every call.
        let found = run(
            scope,
            "let m = 0; for (let i = 0; i < 10; i++) m += document.querySelectorAll('input:required').length; String(m)",
        );
        assert_eq!(found, "10");
        let (final_parses, final_rewrites) = selector_work();
        assert_eq!(final_parses - after_parses, 1);
        assert_eq!(final_rewrites - after_rewrites, 10);
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn shared_selector_text_preserves_coercion_reentrancy_and_state() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<body><div id=a class=target></div><input id=i></body>",
        );
        assert_eq!(
            run(
                scope,
                r"(() => {
                  const target = document.getElementById('a');
                  const marker = Error('coercion');
                  let coercions = 0;
                  const selector = { toString() {
                    coercions++;
                    target.classList.add('ready');
                    if (!target.matches('.ready')) throw Error('reentrant match');
                    return '.ready';
                  }};
                  const answers = [
                    target.matches(selector), target.closest(selector) === target,
                    document.querySelector(selector) === target,
                    document.querySelectorAll(selector).length === 1,
                    document.body.querySelector(selector) === target,
                    document.body.querySelectorAll(selector).length === 1,
                  ];
                  const throwing = { toString() { throw marker; } };
                  try { target.matches(throwing); answers.push(false); }
                  catch (error) { answers.push(error === marker); }
                  const input = document.getElementById('i');
                  input.required = true;
                  answers.push(input.matches(':required'));
                  input.required = false;
                  answers.push(!input.matches(':required'));
                  return String([...answers, coercions]);
                })()",
            ),
            "true,true,true,true,true,true,true,true,true,6"
        );
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn memoized_invalid_selectors_still_throw_chromes_exact_syntax_error() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, "<body><div id=a></div>");
        // Each selector twice, so the second call answers from the memo; the message names
        // the operation and the receiver's interface, which the memo must not fix.
        let errors = run(
            scope,
            r"
              const out = [];
              const div = document.getElementById('a');
              const frag = document.createDocumentFragment();
              for (let i = 0; i < 2; i++) for (const [target, op, sel] of [
                [document, 'querySelector', 'a..b'], [div, 'matches', 'a..b'], [frag, 'querySelectorAll', 'a..b'],
                [div, 'closest', ''], [document, 'querySelectorAll', ''], [div, 'querySelector', ':nope'],
              ]) { try { target[op](sel); out.push('no throw'); } catch (e) { out.push(e.name + ': ' + e.message); } }
              out.join('\n')
            ",
        );
        let expected = [
            "SyntaxError: Failed to execute 'querySelector' on 'Document': 'a..b' is not a valid selector.",
            "SyntaxError: Failed to execute 'matches' on 'Element': 'a..b' is not a valid selector.",
            "SyntaxError: Failed to execute 'querySelectorAll' on 'DocumentFragment': 'a..b' is not a valid selector.",
            "SyntaxError: Failed to execute 'closest' on 'Element': The provided selector is empty.",
            "SyntaxError: Failed to execute 'querySelectorAll' on 'Document': The provided selector is empty.",
            "SyntaxError: Failed to execute 'querySelector' on 'Element': ':nope' is not a valid selector.",
        ]
        .join("\n");
        assert_eq!(errors, format!("{expected}\n{expected}"));
        reset();
    }
    clear_interface_records(isolate);
}

// The memo holds only short selectors (round-1 review #14): a selector over the size bound is
// parsed on every call, so a page minting huge selectors cannot pin megabytes in the memo, and
// its results and Chrome's exact SyntaxError are unchanged.
#[test]
fn oversized_selectors_are_not_memoized_and_keep_their_results_and_errors() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, "<body><div id=a class=x></div>");
        let (parses, _) = selector_work();
        // 2000 units: `div.x` followed by many `, div.x` alternatives (valid), and the same
        // with a trailing `..` (invalid).
        let found = run(
            scope,
            "globalThis.big = 'div.x' + ', div.x'.repeat(285); globalThis.bad = big + '..'; \
             let n = 0; for (let i = 0; i < 3; i++) n += document.querySelectorAll(big).length; \
             String([big.length, n])",
        );
        assert_eq!(found, "2000,3");
        let (after, _) = selector_work();
        assert_eq!(
            after - parses,
            3,
            "an oversized selector is parsed per call"
        );
        let big = format!("div.x{}", ", div.x".repeat(285));
        assert!(!selector_memo_contains(
            &big.encode_utf16().collect::<Vec<_>>()
        ));
        let errors = run(
            scope,
            "const out = []; for (let i = 0; i < 2; i++) try { document.getElementById('a').matches(bad) } \
             catch (e) { out.push(e.message === `Failed to execute 'matches' on 'Element': '${bad}' is not a valid selector.` && e.name) } \
             String(out)",
        );
        assert_eq!(errors, "SyntaxError,SyntaxError");
        assert_eq!(selector_work().0 - after, 2);
        // A short selector is still memoized.
        run(
            scope,
            "document.querySelector('div.x'); document.querySelector('div.x')",
        );
        assert_eq!(selector_work().0 - after, 3);
        assert!(selector_memo_contains(
            &"div.x".encode_utf16().collect::<Vec<_>>()
        ));
        reset();
    }
    clear_interface_records(isolate);
}

// The memo is per page: a new install on the same thread starts it empty (round-1 review #14).
#[test]
fn the_selector_memo_is_cleared_by_each_install() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, "<body><p class=memo-a></p>");
        let units: Vec<u16> = "p.memo-a".encode_utf16().collect();
        assert_eq!(
            run(
                scope,
                "String(document.querySelectorAll('p.memo-a').length)"
            ),
            "1"
        );
        assert!(selector_memo_contains(&units));
        crate::browser_env::install_with_html_checked(
            scope,
            "<body><p class=memo-a></p><p class=memo-a></p>",
        );
        assert!(!selector_memo_contains(&units), "install clears the memo");
        let (parses, _) = selector_work();
        assert_eq!(
            run(
                scope,
                "String(document.querySelectorAll('p.memo-a').length)"
            ),
            "2"
        );
        assert_eq!(selector_work().0 - parses, 1);
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn wrapper_owner_tags_are_small_integers_that_still_name_their_live_tree() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, "<body><p>x</p>");
        let id = DOM_ID.with(std::cell::Cell::get);
        let source = v8::String::new(scope, "document.querySelector('p')").unwrap();
        let p = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        let p = v8::Local::<v8::Object>::try_from(p).unwrap();
        let tag = p.get_internal_field(scope, 1).unwrap();
        let tag = v8::Local::<v8::Value>::try_from(tag).unwrap();
        assert!(tag.is_int32() && !tag.is_big_int(), "owner tag is a Smi");
        assert_eq!(tagged_owner(scope, p), Some(Some(id)));
        assert!(handle_of(scope, p).is_some());
        // The next tree under the same id refuses the old wrapper.
        reset();
        crate::browser_env::install_with_html_checked(scope, "<body><p>y</p>");
        assert_eq!(tagged_owner(scope, p), Some(None));
        assert!(handle_of(scope, p).is_none());
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn flush_builds_no_records_when_nothing_observes() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        // A parser-inserted script keeps the document recording (script preparation), as
        // on every React page.
        crate::browser_env::install_with_html_checked(
            scope,
            "<head><script>1</script></head><body><div id=root></div>",
        );
        assert!(mutation_observers::recording());
        let before = mutation_observers::payloads_built();
        let out = run(
            scope,
            "const root = document.getElementById('root'); for (let i = 0; i < 100; i++) { \
             const d = document.createElement('div'); d.setAttribute('class', 'c' + i); root.appendChild(d); } \
             String(root.children.length)",
        );
        assert_eq!(out, "100");
        assert_eq!(mutation_observers::payloads_built() - before, 0);
        // An observer still receives every record.
        let out = run(
            scope,
            "globalThis.records = []; new MutationObserver(r => records.push(...r)).observe(root, {childList: true}); \
             root.appendChild(document.createElement('span')); root.firstChild.setAttribute('id', 'x'); 'ok'",
        );
        assert_eq!(out, "ok");
        // A microtask checkpoint delivers them to the callback.
        scope.perform_microtask_checkpoint();
        assert_eq!(run(scope, "records.map(r => r.type).join()"), "childList");
        assert_eq!(mutation_observers::payloads_built() - before, 2);
        reset();
    }
    clear_interface_records(isolate);
}

/// A [CEReactions] frame allocates its reaction queue (a V8 array behind a weak global
/// handle) only when a reaction can be queued: with no custom element definition, the DOM
/// calls a React page makes create none (they were a V8 global-handle create and release per
/// call). With a definition, reactions are still queued and delivered in order.
#[test]
fn reaction_frames_allocate_no_queue_without_custom_element_definitions() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, "<body><div id=root></div>");
        let before = custom_elements::reaction_queues_built();
        let out = run(
            scope,
            "const root = document.getElementById('root'); for (let i = 0; i < 100; i++) { \
             const d = document.createElement('div'); d.setAttribute('class', 'c' + i); root.appendChild(d); d.remove(); } \
             String(root.children.length)",
        );
        assert_eq!(out, "0");
        assert_eq!(custom_elements::reaction_queues_built() - before, 0);
        let out = run(
            scope,
            "globalThis.log = []; customElements.define('x-r', class extends HTMLElement { \
             connectedCallback() { log.push('c:' + this.id); } disconnectedCallback() { log.push('d:' + this.id); } \
             attributeChangedCallback(n, o, v) { log.push('a:' + v); } static get observedAttributes() { return ['data-v']; } }); \
             const x = document.createElement('x-r'); x.id = 'one'; root.appendChild(x); x.setAttribute('data-v', '1'); x.remove(); \
             root.innerHTML = '<x-r id=two></x-r>'; log.join()",
        );
        assert_eq!(out, "c:one,a:1,d:one,c:two");
        assert!(custom_elements::reaction_queues_built() - before > 0);
        reset();
    }
    clear_interface_records(isolate);
}

/// `labels` and a label's `control` read a per-tree-version index (each root's elements by id,
/// its label elements in tree order) instead of walking the whole tree on every call:
/// dom-testing-library reads `labels` of every element it matches by role or label text.
/// The index follows every change (ids, `for`, structure).
#[test]
fn label_lookups_walk_the_tree_once_per_version() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, "<body><form id=f></form>");
        run(
            scope,
            "const f = document.getElementById('f'); for (let i = 0; i < 200; i++) { \
             const l = document.createElement('label'); l.htmlFor = 'i' + i; l.textContent = 'L' + i; \
             const input = document.createElement('input'); input.id = 'i' + i; f.append(l, input); } 'ok'",
        );
        let before = control_labels::walk_steps();
        let out = run(
            scope,
            "let n = 0; for (const input of document.querySelectorAll('input')) n += input.labels.length; \
             for (const l of document.querySelectorAll('label')) n += l.control ? 1 : 0; String(n)",
        );
        assert_eq!(out, "400");
        let steps = control_labels::walk_steps() - before;
        assert!(
            steps <= 4 * 410,
            "{steps} walk steps for 400 lookups over 402 nodes"
        );
        let out = run(
            scope,
            "const a = document.getElementById('i0'), b = document.getElementById('i1'); \
             a.id = 'x'; const moved = [a.labels.length, document.querySelector('label').control === null]; \
             b.id = 'i0'; moved.push(b.labels.length, document.querySelector('label').control === b); \
             document.querySelector('label').htmlFor = 'x'; moved.push(a.labels.length, b.labels.length); \
             a.remove(); moved.push(a.labels.length, document.querySelector('label').control === null); JSON.stringify(moved)",
        );
        assert_eq!(out, "[0,true,1,true,1,0,0,true]");
        reset();
    }
    clear_interface_records(isolate);
}

/// The label index is a thread-local keyed on (document id, tree version). A new install on
/// the same thread (turbo-test's next file on a reused worker) starts a new tree whose
/// version restarts, so the same key must never name the previous tree's index: its stale
/// handles made `labels` / `control` flakily wrong in full suite runs.
#[test]
fn a_new_install_never_reuses_the_previous_trees_label_index() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<body><label for=a>A</label><input id=a>",
        );
        assert_eq!(
            run(scope, "String(document.getElementById('a').labels.length)"),
            "1"
        );
        crate::browser_env::install_with_html_checked(
            scope,
            "<body><input id=a><label>B<input id=b></label>",
        );
        assert_eq!(
            run(
                scope,
                "JSON.stringify([document.getElementById('a').labels.length, \
                 document.getElementById('b').labels.length, \
                 document.querySelector('label').control === document.getElementById('b')])"
            ),
            "[0,1,true]"
        );
        reset();
    }
    clear_interface_records(isolate);
}

/// The engine's `$c` dispatcher (every `$c.get(map, key)`, `$c.forEach(list, f)` ...) passes
/// its arguments as array literals, not through `add`'s per-element defineProperty: that cost
/// one runtime call per argument of every internal call (about a fifth of a form-heavy
/// payroll file's CPU). Counted by wrapping `Object.defineProperty` before the install, so the
/// engine captures the counter; the workload's count must stay at the literal-array level.
#[test]
fn internal_dispatch_defines_no_argument_rows() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        run(
            scope,
            "globalThis.__defines = 0; const define = Object.defineProperty; \
             Object.defineProperty = function (o, k, d) { globalThis.__defines++; return define(o, k, d); }; 'ok'",
        );
        crate::browser_env::install_with_html_checked(
            scope,
            "<head><style>.a{color:red;margin:1px 2px}.b .a{padding:3px}</style></head>\
             <body><div class=b><p class=a>x</p><p class=a>y</p><span>z</span></div>",
        );
        let out = run(
            scope,
            "globalThis.__defines = 0; let n = 0; \
             for (let i = 0; i < 50; i++) { document.body.dataset.i = i; \
               for (const el of document.querySelectorAll('*')) n += getComputedStyle(el).color.length; } \
             String(globalThis.__defines)",
        );
        let defines: u64 = out.parse().unwrap();
        assert!(
            defines < 3_000,
            "{defines} defineProperty calls for 50 style passes"
        );
        reset();
    }
    clear_interface_records(isolate);
}

/// Every mutation-observer flush (each dispatched event) asks whether a checked radio's form
/// owner changed. The owners follow the tree only, so a flush with no tree change since the
/// last scan must not walk every checked radio again (React suites keep many: every unmounted
/// but still-checked radio stays registered). The owners still follow real changes.
#[test]
fn radio_owner_scans_run_once_per_tree_version() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<body><form id=f><input type=radio name=r id=a checked></form>\
             <form id=g></form><input type=radio name=r id=b form=g checked><button id=x>x</button>",
        );
        run(scope, "document.getElementById('x').click(); 'ok'");
        let before = form_checked_state::owner_scans();
        run(
            scope,
            "const x = document.getElementById('x'); for (let i = 0; i < 100; i++) x.click(); 'ok'",
        );
        let scans = form_checked_state::owner_scans() - before;
        assert!(
            scans <= 1,
            "{scans} radio owner scans for 100 clicks without a DOM change"
        );
        let out = run(
            scope,
            "const a = document.getElementById('a'), b = document.getElementById('b'); \
             document.getElementById('g').append(a); document.getElementById('x').click(); \
             const c = document.createElement('input'); c.type = 'radio'; c.name = 'r'; \
             document.getElementById('g').append(c); c.checked = true; \
             JSON.stringify([a.form.id, a.checked, b.checked, c.checked])",
        );
        assert_eq!(out, "[\"g\",false,false,true]");
        reset();
    }
    clear_interface_records(isolate);
}

/// A stable computed style (validated with its whole ancestor chain at an unchanged tree,
/// selector, CSSOM and state version) is reused without recomputing its cache key or walking
/// its ancestors again: each property read of a computed declaration re-reads the style, and
/// testing-library's visibility checks read every ancestor's, which made role queries
/// quadratic in depth. Any change still reaches the next read.
#[test]
fn stable_computed_styles_skip_the_key_and_ancestor_walk() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<head><style>.leaf{color:red}.big{font-size:30px}</style></head><body><div id=root></div>",
        );
        run(
            scope,
            "let at = document.getElementById('root'); for (let i = 0; i < 30; i++) { \
             const d = document.createElement('div'); at.append(d); at = d; } \
             at.className = 'leaf'; at.id = 'leaf'; getComputedStyle(at).color",
        );
        let before = style_generation_reads();
        let out = run(
            scope,
            "(() => { const leaf = document.getElementById('leaf'); let n = 0; \
             for (let i = 0; i < 100; i++) { const s = getComputedStyle(leaf); n += s.color.length + s.display.length; } \
             return String(n); })()",
        );
        assert_eq!(out, String::from("1900"));
        let reads = style_generation_reads() - before;
        assert!(reads <= 10, "{reads} full cache keys for 300 stable reads");
        let out = run(
            scope,
            "(() => { const leaf = document.getElementById('leaf'), s = getComputedStyle(leaf); \
             const out = [s.color, s.fontSize]; leaf.className = ''; out.push(s.color); \
             document.getElementById('root').firstChild.className = 'big'; out.push(s.fontSize); \
             return JSON.stringify(out); })()",
        );
        assert_eq!(
            out,
            "[\"rgb(255, 0, 0)\",\"16px\",\"rgb(0, 0, 0)\",\"30px\"]"
        );
        reset();
    }
    clear_interface_records(isolate);
}

/// An animation joining or leaving an element moves its style generation (the tree's selector
/// version) but changes no stylesheet: the owner's sheet list, keyed on that version, must not
/// be reread for it (MUI transitions start and end on every interaction). A real sheet change
/// still reaches the next read.
#[test]
fn animation_changes_do_not_reread_the_sheet_list() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<head><style>#a{color:red}</style></head><body><div id=a>x</div>",
        );
        run(
            scope,
            "getComputedStyle(document.getElementById('a')).color",
        );
        let before = sheet_reads();
        let out = run(
            scope,
            "(() => { const a = document.getElementById('a'); let n = 0; \
             for (let i = 0; i < 50; i++) { const anim = a.animate([{opacity: 0}, {opacity: 1}], 1000); \
               n += getComputedStyle(a).color.length; anim.cancel(); n += getComputedStyle(a).color.length; } \
             return String(n); })()",
        );
        assert_eq!(out, "1400");
        let reads = sheet_reads() - before;
        assert!(
            reads <= 4,
            "{reads} sheet list rereads for 100 animation changes"
        );
        let out = run(
            scope,
            "(() => { const s = document.createElement('style'); s.textContent = '#a{color:blue}'; \
             document.head.append(s); return getComputedStyle(document.getElementById('a')).color; })()",
        );
        assert_eq!(out, "rgb(0, 0, 255)");
        reset();
    }
    clear_interface_records(isolate);
}

/// A selector with a `:` none of the state-dependent transforms (popover, dialog, interest,
/// form, view transition) applies to skips them: whether each applies is a property of the
/// selector text, kept per selector, so `matches(':focus-visible')` or `closest('li:hover')`
/// on every pointer event parses it once, not five times per call. A transform that applies
/// still runs on every call (its answer reads live state).
#[test]
fn transforms_that_cannot_apply_are_skipped_per_selector() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<body><ul><li id=a>a</li><li id=b><input id=i disabled></li></ul>",
        );
        let before = SELECTOR_WORK.with(|work| work.transforms.get());
        let out = run(
            scope,
            "const a = document.getElementById('a'), i = document.getElementById('i'); let n = 0; \
             for (let k = 0; k < 100; k++) { n += a.matches('li:first-child') ? 1 : 0; n += a.matches(':focus-visible') ? 1 : 0; } String(n)",
        );
        assert_eq!(out, "100");
        let skipped = SELECTOR_WORK.with(|work| work.transforms.get()) - before;
        assert!(
            skipped <= 10,
            "{skipped} transform runs for 200 calls of two transform-free selectors"
        );
        let before = SELECTOR_WORK.with(|work| work.transforms.get());
        let out = run(
            scope,
            "let m = 0; for (let k = 0; k < 10; k++) { m += i.matches(':disabled') ? 1 : 0; i.disabled = k % 2 === 0; } String(m)",
        );
        assert_eq!(out, "6");
        assert!(
            SELECTOR_WORK.with(|work| work.transforms.get()) - before >= 10,
            "a transform that applies runs every call"
        );
        reset();
    }
    clear_interface_records(isolate);
}

/// A node getter decodes its holder's owner tag once: the tag routes the call to the
/// holder's DOM and proves its handle live (stale wrappers stay refused, turbo-dom#224).
#[test]
fn node_getters_decode_the_owner_tag_once_per_call() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, "<body><div id=a><b>x</b></div>");
        run(scope, "globalThis.a = document.getElementById('a'); 'ok'");
        let before = TAG_READS.with(std::cell::Cell::get);
        let out = run(
            scope,
            "const body = document.body; let n = 0; for (let i = 0; i < 1000; i++) { n += a.parentNode === body ? 1 : 0; } String(n)",
        );
        assert_eq!(out, "1000");
        let reads = TAG_READS.with(std::cell::Cell::get) - before;
        assert!(
            reads <= 2100,
            "{reads} owner-tag decodes for 1000 parentNode reads"
        );
        reset();
    }
    clear_interface_records(isolate);
}

/// A projected DOM accessor (every public node getter and setter goes through
/// `dom_accessor_dispatch`) reads the native template accessor through a reused raw view of
/// its DOM, not a new template instance per call; reentrant calls take their own view. The
/// values, `this` checks and stale-wrapper refusal are unchanged.
#[test]
fn dom_accessor_dispatch_reuses_raw_views() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<body><div id=a><b>x</b><i>y</i></div>",
        );
        run(scope, "globalThis.a = document.getElementById('a'); 'ok'");
        let before = RAW_VIEWS_BUILT.with(std::cell::Cell::get);
        let reclaimed_before = RAW_VIEWS_RECLAIMED.with(std::cell::Cell::get);
        let out = run(
            scope,
            "let n = 0; for (let i = 0; i < 1000; i++) { n += a.parentNode === document.body ? 1 : 0; \
             n += a.firstChild.nextSibling.nodeName === 'I' ? 1 : 0; a.firstChild.textContent = 'x' + (i % 3); } \
             String(n) + ':' + a.textContent",
        );
        assert_eq!(out, "2000:x0y");
        let built = RAW_VIEWS_BUILT.with(std::cell::Cell::get) - before;
        let reclaimed = RAW_VIEWS_RECLAIMED.with(std::cell::Cell::get) - reclaimed_before;
        // Weak pooled views may be collected between calls, including from snapshots.
        // Replacing a collected view does not grow the live reuse pool.
        assert!(
            built <= 8 + reclaimed,
            "{built} raw views built ({reclaimed} reclaimed) for ~16000 projected accessor calls"
        );
        let thrown = run(
            scope,
            "const get = Object.getOwnPropertyDescriptor(Node.prototype, 'parentNode').get; \
             try { get.call({}); 'no' } catch (e) { e.constructor.name + ':' + e.message }",
        );
        assert_eq!(thrown, "TypeError:Illegal invocation");
        reset();
    }
    clear_interface_records(isolate);
}

/// The projected nodeType getter can reuse the kind computed during its existing
/// brand check without creating a raw template view.
#[test]
fn projected_node_type_reuses_validated_kind() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, "<body><div id=a>x</div></body>");
        assert_eq!(run(scope, "globalThis.ntNode = document.getElementById('a'); globalThis.ntGet = Object.getOwnPropertyDescriptor(Node.prototype, 'nodeType').get; 'ready'"), "ready");
        // A cold read and a warm read must both use the direct branch. A distinct
        // projected property remains on the existing raw-view path.
        let cold_direct = NODE_TYPE_DIRECT_CALLS.with(std::cell::Cell::get);
        let cold_views = RAW_VIEWS_BUILT.with(std::cell::Cell::get);
        assert_eq!(run(scope, "String(ntGet.call(ntNode))"), "1");
        assert_eq!(
            NODE_TYPE_DIRECT_CALLS.with(std::cell::Cell::get) - cold_direct,
            1
        );
        assert_eq!(RAW_VIEWS_BUILT.with(std::cell::Cell::get) - cold_views, 0);
        scope.low_memory_notification();
        assert_eq!(run(scope, "String(ntGet.call(ntNode))"), "1");
        assert_eq!(
            NODE_TYPE_DIRECT_CALLS.with(std::cell::Cell::get) - cold_direct,
            2
        );
        let before_other = NODE_TYPE_DIRECT_CALLS.with(std::cell::Cell::get);
        assert_eq!(run(scope, "ntNode.nodeName"), "DIV");
        assert_eq!(
            NODE_TYPE_DIRECT_CALLS.with(std::cell::Cell::get),
            before_other
        );
        let views_before = RAW_VIEWS_BUILT.with(std::cell::Cell::get);
        let direct_before = NODE_TYPE_DIRECT_CALLS.with(std::cell::Cell::get);
        assert_eq!(run(scope, "let total = 0; for (let i = 0; i < 1000; i++) total += ntGet.call(ntNode); String(total)"), "1000");
        assert_eq!(RAW_VIEWS_BUILT.with(std::cell::Cell::get) - views_before, 0);
        assert_eq!(
            NODE_TYPE_DIRECT_CALLS.with(std::cell::Cell::get) - direct_before,
            1000
        );
        assert_eq!(
            run(
                scope,
                r#"(() => {
          const values = [document, document.body, document.createTextNode('x'),
            document.createComment('x'), document.createDocumentFragment(),
            document.createAttribute('a'), document.implementation.createDocumentType('html', '', '')];
          const types = values.map(x => ntGet.call(x)).join(',');
          const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
          const math = document.createElementNS('http://www.w3.org/1998/Math/MathML', 'math');
          const foreignDoc = document.implementation.createHTMLDocument('foreign');
          const foreign = foreignDoc.createElement('span');
          const before = ntGet.call(foreign);
          document.adoptNode(foreign);
          const after = ntGet.call(foreign);
          let error; try { ntGet.call({}); } catch (e) { error = e.name + ':' + e.message; }
          let proxyError; try { ntGet.call(new Proxy(ntNode, {})); } catch (e) { proxyError = e.name; }
          return types + '|' + [ntGet.call(svg), ntGet.call(math), before, after].join(',') + '|' + error + '|' + proxyError;
        })()"#
            ),
            "9,1,3,8,11,2,10|1,1,1,1|TypeError:Illegal invocation|TypeError"
        );
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn projected_node_type_across_realms_and_adoption() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let root = v8::Context::new(scope, Default::default());
        let child = v8::Context::new(scope, Default::default());
        let token = v8::String::new(scope, "node-type-origin").unwrap();
        root.set_security_token(token.into());
        child.set_security_token(token.into());
        for context in [root, child] {
            let scope = &mut v8::ContextScope::new(scope, context);
            crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body>");
        }
        let scope = &mut v8::ContextScope::new(scope, root);
        let global = root.global(scope);
        let key = v8::String::new(scope, "peerForTest").unwrap();
        let child_global = child.global(scope);
        global.set(scope, key.into(), child_global.into());
        assert_eq!(
            run(
                scope,
                r#"(() => {
            const foreign = peerForTest.document.createElement('span');
            const ownGet = Object.getOwnPropertyDescriptor(Node.prototype, 'nodeType').get;
            const peerGet = Object.getOwnPropertyDescriptor(peerForTest.Node.prototype, 'nodeType').get;
            const before = [ownGet.call(foreign), peerGet.call(foreign)];
            document.adoptNode(foreign);
            const after = [ownGet.call(foreign), peerGet.call(foreign)];
            return before.concat(after).join(',');
        })()"#
            ),
            "1,1,1,1"
        );
        reset();
    }
    clear_interface_records(isolate);
}

fn crossings() -> usize {
    NATIVE_CROSSINGS.with(std::cell::Cell::get)
}

/// 0.7.1 item 1: the engine-JS getters dom-testing-library reads hardest (`document.body`,
/// `children`, `labels`) cost about one native crossing per read, not a JS walk of projected
/// accessor round trips. Identity, liveness and brand checks are unchanged.
#[test]
fn hot_engine_getters_cost_one_native_crossing() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<body><div id=d>t<b></b>u<i></i><!--c--><s></s></div><label for=x>L</label><input id=x>",
        );
        run(
            scope,
            "globalThis.d = document.getElementById('d'); globalThis.x = document.getElementById('x'); 'ok'",
        );
        let before = crossings();
        let out = run(
            scope,
            "const b = document.body; let n = 0; for (let i = 0; i < 1000; i++) n += document.body === b ? 1 : 0; String(n)",
        );
        assert_eq!(out, "1000");
        let used = crossings() - before;
        assert!(
            used <= 1100,
            "{used} crossings for 1000 document.body reads"
        );

        // A control round (the same mutations, no `children`) prices the mutations alone.
        let before = crossings();
        run(
            scope,
            "for (let i = 0; i < 300; i++) d.append(document.createElement('p')); 'ok'",
        );
        let control = crossings() - before;
        run(
            scope,
            "d.querySelectorAll('p').forEach(p => p.remove()); 'ok'",
        );
        let before = crossings();
        let out = run(
            scope,
            "let k = 0; for (let i = 0; i < 300; i++) { d.append(document.createElement('p')); \
             const c = d.children; k += c === d.children && c.length === 4 + i ? 1 : 0; } String(k)",
        );
        assert_eq!(out, "300");
        let used = crossings() - before - control;
        // two getter reads + one length read per round, the list re-read once per mutation.
        assert!(
            used <= 300 * 5,
            "{used} crossings for 300 mutate+children rounds over the control"
        );
        let out = run(
            scope,
            "const cc = d.children; const q = [cc[0].localName, cc[2].localName, cc.length]; \
             d.firstElementChild.remove(); q.push(cc[0].localName, cc.length, [...cc].length); \
             d.querySelectorAll('p').forEach(p => p.remove()); q.push(cc.length); JSON.stringify(q)",
        );
        assert_eq!(out, r#"["b","s",303,"i",302,302,2]"#);

        let before = crossings();
        let out = run(
            scope,
            "const l = x.labels; let m = 0; for (let i = 0; i < 1000; i++) m += x.labels === l ? 1 : 0; String(m) + ':' + l.length",
        );
        assert_eq!(out, "1000:1");
        let used = crossings() - before;
        assert!(used <= 1100, "{used} crossings for 1000 labels reads");

        let out = run(
            scope,
            "\
             const tries = [() => Object.getOwnPropertyDescriptor(Document.prototype, 'body').get.call(d), \
             () => Object.getOwnPropertyDescriptor(Element.prototype, 'children').get.call(document), \
             () => Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'labels').get.call(d), \
             () => Object.getOwnPropertyDescriptor(Document.prototype, 'body').get.call({})]; \
             tries.map(f => { try { f(); return 'no'; } catch (e) { return e.constructor.name + ':' + e.message; } }).join('|')",
        );
        assert_eq!(
            out,
            "TypeError:Illegal invocation|TypeError:Illegal invocation|TypeError:Illegal invocation|TypeError:Illegal invocation"
        );
        let out = run(
            scope,
            "const h = document.implementation.createHTMLDocument('t'); const f = h.createElement('frameset'); \
             h.documentElement.replaceChild(f, h.body); const r = [h.body === f]; h.documentElement.remove(); r.push(h.body); JSON.stringify(r)",
        );
        assert_eq!(out, "[true,null]");
        reset();
    }
    clear_interface_records(isolate);
}

/// The `{__proto__: null, ...}` literals left in `source`'s hot function at `marker`: the body
/// from the first `{` after the marker to its matching `}` (`whole_line`: the marker's line).
fn null_proto_literals(source: &str, marker: &str, whole_line: bool) -> usize {
    let start = source
        .find(marker)
        .unwrap_or_else(|| panic!("hot path {marker:?} not found"));
    let rest = &source[start..];
    let body = if whole_line {
        rest.lines().next().unwrap_or("")
    } else {
        let open = rest.find('{').expect("function body");
        let mut depth = 0usize;
        let mut end = rest.len();
        for (index, ch) in rest[open..].char_indices() {
            match ch {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = open + index + 1;
                        break;
                    }
                }
                _ => {}
            }
        }
        &rest[..end]
    };
    body.replace(' ', "").matches("__proto__:null").count()
}

/// 0.7.1 item 3: the per-call computed-style and collection paths build no
/// `{__proto__: null, ...}` literal per call (V8 makes each a slow dictionary-mode object
/// and the profile's CreateShallowObjectLiteral / dictionary lookups are their cost): static
/// tables are hoisted, records come from fixed-shape constructors, and row descriptors are
/// one reused null-prototype descriptor.
#[test]
fn hot_computed_style_and_collection_paths_build_no_null_proto_literals() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/");
    let read = |name: &str| std::fs::read_to_string(format!("{dir}{name}")).unwrap();
    let browser_env = read("browser_env.js");
    let document_basics = read("document_basics.js");
    let form_collections = read("form_collections.js");
    let typed_om = read("typed_om.js");
    let sites = [
        (&browser_env, "var add=function(list,value){", false),
        (&browser_env, "function computedFonts(", false),
        (&browser_env, "function groupContext(", false),
        (&browser_env, "function appliedGroupRules(", false),
        (&browser_env, "function appliedSheetEntries(", false),
        (&browser_env, "function appliedEntryMatch(", false),
        (&document_basics, "const collectionOwn=", true),
        (&form_collections, "const row = (array, item) =>", false),
        (&typed_om, "const push = (array, value) =>", true),
        (&typed_om, "const toArray = (array) =>", true),
    ];
    let left: Vec<String> = sites
        .iter()
        .filter_map(|(source, marker, line)| {
            let count = null_proto_literals(source, marker, *line);
            (count > 0).then(|| format!("{marker} x{count}"))
        })
        .collect();
    assert!(
        left.is_empty(),
        "per-call null-prototype literals left: {left:?}"
    );
}

/// 0.7.1 item 2: a cached live collection (`childNodes`, `children`, `getElementsBy*`)
/// learns of mutations from an epoch the engine pushes on every tree write, so an indexed,
/// `length` or iterator read between mutations makes no native crossing (it used to ask
/// for the tree stamp on every read). Liveness and identity are unchanged.
#[test]
fn live_collection_reads_between_mutations_cross_nothing() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<body><ul id=u><li>a</li><li>b</li><li class=k>c</li></ul>",
        );
        run(
            scope,
            "globalThis.u = document.getElementById('u'); globalThis.nodes = u.childNodes; \
             globalThis.kids = u.children; globalThis.ks = document.getElementsByClassName('k'); \
             nodes.length; kids.length; ks.length; 'ok'",
        );
        let before = crossings();
        let out = run(
            scope,
            "let n = 0; for (let i = 0; i < 1000; i++) { n += nodes.length + kids.length + ks.length; \
             n += nodes[i % 3] === kids[i % 3] ? 1 : 0; for (const k of kids) n += k === ks[0] ? 1 : 0; } String(n)",
        );
        assert_eq!(out, "9000");
        let used = crossings() - before;
        assert!(
            used <= 10,
            "{used} crossings for 1000 rounds of reads with no mutation"
        );
        let out = run(
            scope,
            "const r = [nodes === u.childNodes, kids === u.children]; const li = document.createElement('li'); \
             u.append(li); r.push(nodes.length, kids[3] === li); li.className = 'k'; r.push(ks.length, ks[1] === li); \
             u.firstChild.remove(); r.push(nodes.length, kids.length, kids[0].textContent); \
             u.textContent = ''; r.push(nodes.length, kids.length, ks.length, nodes[0], [...kids].length); \
             const other = document.implementation.createHTMLDocument('o'); other.body.append(document.adoptNode(u)); \
             u.append(other.createElement('i')); r.push(nodes.length, kids[0].localName); JSON.stringify(r)",
        );
        assert_eq!(
            out,
            r#"[true,true,4,true,2,true,3,3,"b",0,0,0,null,0,1,"i"]"#
        );
        reset();
    }
    clear_interface_records(isolate);
}

fn title_work(body_rows: usize, iterations: usize) -> (usize, std::time::Duration) {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    let result;
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        let html = format!(
            "<!doctype html><title> first\n title </title><body>{}",
            "<div><span>row</span></div>".repeat(body_rows)
        );
        crate::browser_env::install_with_html_checked(scope, &html);
        let before = NATIVE_CROSSINGS.with(std::cell::Cell::get);
        let started = std::time::Instant::now();
        assert_eq!(run(scope, &format!("(() => {{for(let i=0;i<{iterations};i++) {{if(document.title!=='first title')throw Error('title');document.title=' first\\n title ';}}return 'ok';}})()")), "ok");
        result = (
            NATIVE_CROSSINGS.with(std::cell::Cell::get) - before,
            started.elapsed(),
        );
        reset();
    }
    clear_interface_records(isolate);
    result
}

#[test]
fn title_search_stops_before_unrelated_body_content() {
    let (small, _) = title_work(0, 20);
    let (large, _) = title_work(2_000, 20);
    assert_eq!(
        large, small,
        "title reads/writes must stop at the first title"
    );
}

/// Reusable offline harness: TITLE_ROWS=5000 TITLE_ITERATIONS=200 cargo test -p
/// turbo-dom-browser-env title_search_scaling -- --ignored --nocapture.
/// The counter is the gate; timings are diagnostic, never a pass threshold.
#[test]
#[ignore = "scalable offline performance harness"]
fn title_search_scaling() {
    let rows = std::env::var("TITLE_ROWS")
        .ok()
        .map_or(5_000, |v| v.parse().unwrap());
    let iterations = std::env::var("TITLE_ITERATIONS")
        .ok()
        .map_or(200, |v| v.parse().unwrap());
    let (baseline, _) = title_work(0, iterations);
    for size in [0, rows / 10, rows] {
        let (crossings, elapsed) = title_work(size, iterations);
        assert_eq!(crossings, baseline);
        println!("title rows={size} iterations={iterations} native_crossings={crossings} elapsed_ms={:.3}", elapsed.as_secs_f64() * 1000.0);
    }
}

#[test]
fn title_search_keeps_document_order_and_mutation_semantics() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<!doctype html><title>head</title><body>",
        );
        assert_eq!(
            run(
                scope,
                r"(() => {
          const out = [document.title];
          const first = document.querySelector('title'); first.remove();
          const svg = document.createElementNS('http://www.w3.org/2000/svg', 'title');
          svg.textContent = 'svg'; document.body.append(svg);
          const later = document.createElement('title'); later.textContent = ' body\n title ';
          document.body.append(later); out.push(document.title);
          document.title = 'changed'; out.push(later.textContent, svg.textContent);
          document.head.append(first); out.push(document.title);
          first.remove(); later.remove(); out.push(document.title);
          document.title = 'inserted'; out.push(document.head.firstChild.localName, document.title);
          document.head.remove();
          document.title = 'no head'; out.push(document.title);
          return JSON.stringify(out);
        })()"
            ),
            r#"["head","body title","changed","svg","head","","title","inserted",""]"#
        );
        reset();
    }
    clear_interface_records(isolate);
}

// Scratch diagnostic. Separate V8 context, not the bridged iframe implementation.
#[test]
fn node_type_independent_context_matches_chrome158_control() {
    use sha2::{Digest, Sha256};
    let probe = include_str!("node_type_stable_chrome_probe.js");
    let receipt: serde_json::Value =
        serde_json::from_str(include_str!("node_type_chrome158_0_8127_88.json")).unwrap();
    assert_eq!(receipt["channel"], "Stable");
    assert_eq!(receipt["version"], "158.0.8127.88");
    assert_eq!(receipt["runtime"]["product"], "Chrome/158.0.8127.88");
    assert_eq!(receipt["runtime"]["jsVersion"], "15.8.62.31");
    assert_eq!(
        receipt["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let parent = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, parent);
        crate::browser_env::install_with_html_checked(scope, "<!doctype html><body></body>");
        let child = v8::Context::new(scope, Default::default());
        child.set_security_token(parent.get_security_token(scope));
        let child_global = {
            let inner = &mut v8::ContextScope::new(scope, child);
            crate::browser_env::install_independent_html_checked(
                inner,
                "<!doctype html><body>child</body>",
            );
            child.global(inner)
        };
        let parent_global = scope.get_current_context().global(scope);
        let key = v8::String::new(scope, "__oracleChildWindow").unwrap();
        parent_global.set(scope, key.into(), child_global.into());
        let setup = run(scope, "JSON.stringify([typeof __oracleChildWindow.Node, typeof __oracleChildWindow.TypeError, __oracleChildWindow.Node !== Node, __oracleChildWindow.document !== document])");
        assert_eq!(
            setup, "[\"function\",\"function\",true,true]",
            "independent child context lacks a distinct installed realm"
        );
        let expression = format!("JSON.stringify(({probe})(__oracleChildWindow))");
        let actual: serde_json::Value = serde_json::from_str(&run(scope, &expression)).unwrap();
        let mut differences = Vec::new();
        crate::browser_env::reference_target::probe_harness::differences(
            "result",
            &actual,
            &receipt["result"],
            &mut differences,
        );
        assert!(
            differences.is_empty(),
            "Chrome nodeType differences:\n{}",
            differences.join("\n")
        );
        reset();
    }
    clear_interface_records(isolate);
}

struct NodeTypeRawGuard(bool);
impl NodeTypeRawGuard {
    fn new(force: bool) -> Self {
        Self(NODE_TYPE_FORCE_RAW.with(|value| value.replace(force)))
    }
}
impl Drop for NodeTypeRawGuard {
    fn drop(&mut self) {
        NODE_TYPE_FORCE_RAW.with(|value| value.set(self.0));
    }
}

#[test]
fn node_type_raw_and_shortcut_lifecycle_and_termination() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, "<body><main id=root></main></body>");
        let mut outcomes = Vec::new();
        for raw in [false, true] {
            let _guard = NodeTypeRawGuard::new(raw);
            run(scope, "globalThis.ntForeign = document.implementation.createHTMLDocument('foreign'); globalThis.ntForeignNode = ntForeign.createElement('span'); 'ready'");
            RAW_VIEWS.with(|views| views.borrow_mut().1.clear());
            let direct_before = NODE_TYPE_DIRECT_CALLS.with(std::cell::Cell::get);
            let raw_before = NODE_TYPE_RAW_CALLS.with(std::cell::Cell::get);
            let built_before = RAW_VIEWS_BUILT.with(std::cell::Cell::get);
            let result = run(
                scope,
                r"(() => {
                const get = Object.getOwnPropertyDescriptor(Node.prototype, 'nodeType').get;
                return JSON.stringify([get.call(ntForeignNode), get.call(ntForeignNode)]);
            })()",
            );
            let direct = NODE_TYPE_DIRECT_CALLS.with(std::cell::Cell::get) - direct_before;
            let raw_calls = NODE_TYPE_RAW_CALLS.with(std::cell::Cell::get) - raw_before;
            assert_eq!((direct, raw_calls), if raw { (0, 2) } else { (2, 0) });
            let built = RAW_VIEWS_BUILT.with(std::cell::Cell::get) - built_before;
            if raw {
                assert_eq!(built, 1, "raw cold/warm pool");
            } else {
                assert_eq!(built, 0);
            }
            outcomes.push(result);
            for checkpoint in [
                "node-type:entered",
                "node-type:validated",
                if raw {
                    "node-type:raw-return"
                } else {
                    "node-type:direct-return"
                },
            ] {
                v8::tc_scope!(let caught, scope);
                TERMINATE_AT.with(|at| at.set(Some((checkpoint, Some(false)))));
                let source = v8::String::new(caught, "Object.getOwnPropertyDescriptor(Node.prototype, 'nodeType').get.call(document)").unwrap();
                let result =
                    v8::Script::compile(caught, source, None).and_then(|script| script.run(caught));
                assert!(result.is_none(), "{checkpoint} completed");
                assert!(caught.has_terminated(), "{checkpoint} did not terminate");
                assert!(
                    TERMINATE_AT.with(|at| at.replace(None)).is_none(),
                    "checkpoint not reached"
                );
                caught.cancel_terminate_execution();
                caught.reset();
            }
            assert_eq!(run(scope, "String(document.nodeType)"), "9");
        }
        assert_eq!(outcomes[0], outcomes[1]);
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn node_type_raw_and_direct_pending_mutation_reaction_and_gc() {
    fn object<'s>(scope: &mut v8::PinScope<'s, '_>, source: &str) -> v8::Local<'s, v8::Object> {
        let source = v8::String::new(scope, source).unwrap();
        let value = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        v8::Local::<v8::Object>::try_from(value).unwrap()
    }
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, "<body><main id=root></main></body>");
        let mut outcomes = Vec::new();
        for (index, raw) in [false, true].into_iter().enumerate() {
            let _guard = NodeTypeRawGuard::new(raw);
            let setup = format!(
                r"(() => {{
                globalThis.ntReactions = 0; globalThis.ntRecords = 0;
                globalThis.ntObserver = new MutationObserver(records => ntRecords += records.length); ntObserver.observe(document.getElementById('root'), {{ childList: true }});
                customElements.define('x-node-type-{index}', class extends HTMLElement {{ connectedCallback() {{ ntReactions++; }} }});
                globalThis.ntPending = document.createElement('x-node-type-{index}');
                (() => {{ const doc = document.implementation.createHTMLDocument('foreign'); globalThis.ntReceiver = doc.createElement('div'); }})();
                globalThis.ntGetter = Object.getOwnPropertyDescriptor(Node.prototype, 'nodeType').get;
                return 'ready';
            }})()"
            );
            assert_eq!(run(scope, &setup), "ready");
            let (root, custom, node, document) = {
                v8::scope!(let inner, scope);
                let root = object(inner, "document.getElementById('root')");
                let custom = object(inner, "ntPending");
                let node = object(inner, "ntReceiver");
                let document = object(inner, "ntReceiver.ownerDocument");
                assert_ne!(
                    tagged_owner(inner, node).flatten().unwrap(),
                    DOM_ID.with(std::cell::Cell::get)
                );
                (
                    handle_of(inner, root).unwrap(),
                    handle_of(inner, custom).unwrap(),
                    v8::Weak::new(inner, node),
                    v8::Weak::new(inner, document),
                )
            };
            scope.low_memory_notification();
            assert!(
                !node.is_empty() && !document.is_empty(),
                "foreign owner must be live while held"
            );
            with_tree_mut(|tree| tree.append_child(root, custom));
            let direct_before = NODE_TYPE_DIRECT_CALLS.with(std::cell::Cell::get);
            let raw_before = NODE_TYPE_RAW_CALLS.with(std::cell::Cell::get);
            let state = run(scope, "JSON.stringify([ntReactions, ntRecords, ntGetter.call(ntReceiver), ntReactions, ntRecords])");
            assert_eq!(
                NODE_TYPE_DIRECT_CALLS.with(std::cell::Cell::get) - direct_before,
                usize::from(!raw)
            );
            assert_eq!(
                NODE_TYPE_RAW_CALLS.with(std::cell::Cell::get) - raw_before,
                usize::from(raw)
            );
            scope.perform_microtask_checkpoint();
            let after = run(scope, "JSON.stringify([ntReactions, ntRecords])");
            outcomes.push((state, after));
            run(
                scope,
                "ntObserver.disconnect(); ntReceiver = null; ntPending = null; 'released'",
            );
            {
                v8::scope!(let inner, scope);
                flush_ownership(inner);
            }
            for _ in 0..3 {
                scope.low_memory_notification();
            }
            sweep_collected_documents();
            assert!(node.is_empty(), "foreign node must be collectable");
            assert!(document.is_empty(), "foreign owner must be collectable");
        }
        assert_eq!(
            outcomes[0], outcomes[1],
            "accessors changed pending mutation/reaction state"
        );
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn collection_record_get_keeps_each_native_callback_boundary() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, "<!doctype html><body>");
        collection_records::register(scope);
        let before = NATIVE_CROSSINGS.with(std::cell::Cell::get);
        assert_eq!(run(scope, "(() => { const o = {}; return [__getCollectionRecord(o), __getCollectionRecord(o), __getCollectionRecord(o)].every(x => x === undefined) ? 'ok' : 'bad'; })()"), "ok");
        assert_eq!(NATIVE_CROSSINGS.with(std::cell::Cell::get) - before, 3);
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn collection_get_boundaries_deliver_pending_reactions_and_observer_records() {
    fn object<'s>(scope: &mut v8::PinScope<'s, '_>, source: &str) -> v8::Local<'s, v8::Object> {
        let source = v8::String::new(scope, source).unwrap();
        let value = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        v8::Local::<v8::Object>::try_from(value).unwrap()
    }
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, "<body><main id=root></main></body>");
        collection_records::register(scope);
        assert_eq!(
            run(
                scope,
                r"(() => {
            globalThis.collectionEvents = [];
            globalThis.collectionObserver = new MutationObserver(() => collectionEvents.push('observer'));
            collectionObserver.observe(document.getElementById('root'), { childList: true });
            customElements.define('x-collection-boundary', class extends HTMLElement {
                connectedCallback() { collectionEvents.push('connected'); }
            });
            globalThis.collectionPending = document.createElement('x-collection-boundary');
            globalThis.collectionObject = {};
            return 'ready';
        })()"
            ),
            "ready"
        );
        let root = object(scope, "document.getElementById('root')");
        let pending = object(scope, "collectionPending");
        let root = handle_of(scope, root).unwrap();
        let pending = handle_of(scope, pending).unwrap();
        with_tree_mut(|tree| tree.append_child(root, pending));
        PROFILE_NATIVE_ENTRIES.with(|entries| *entries.borrow_mut() = Some(HashMap::new()));
        let trace = run(
            scope,
            r"(() => {
            const result = [collectionEvents.join(',')];
            __getCollectionRecord(collectionObject);
            result.push(collectionEvents.join(','), collectionObserver.takeRecords().length);
            __getCollectionRecord(collectionObject);
            result.push(collectionEvents.join(','), collectionObserver.takeRecords().length);
            return JSON.stringify(result);
        })()",
        );
        let callbacks: usize = take_native_entry_profile()
            .into_iter()
            .filter(|(name, _)| name.contains("collection_records::get_callback"))
            .map(|(_, count)| count)
            .sum();
        assert_eq!(callbacks, 2, "distinct JS calls must cross both boundaries");
        let result: serde_json::Value = serde_json::from_str(&trace).unwrap();
        assert_eq!(result[0], "");
        assert_eq!(result[1], "connected");
        assert_eq!(result[2], 1);
        assert_eq!(result[3], "connected");
        assert_eq!(result[4], 0);
        run(scope, "collectionObserver.disconnect(); 'done'");
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn collection_get_termination_retains_ownership_checkpoints() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, "<!doctype html><body>");
        collection_records::register(scope);
        assert_eq!(
            run(scope, "globalThis.collectionObject = {}; 'ready'"),
            "ready"
        );
        for (checkpoint, expected_calls) in [
            ("method:pinned", 0),
            ("method:called", 1),
            ("method:flushed", 1),
            ("method:reconciled", 1),
        ] {
            v8::tc_scope!(let caught, scope);
            let before = NATIVE_CROSSINGS.with(std::cell::Cell::get);
            TERMINATE_AT.with(|at| at.set(Some((checkpoint, Some(false)))));
            let source =
                v8::String::new(caught, "__getCollectionRecord(collectionObject)").unwrap();
            let result =
                v8::Script::compile(caught, source, None).and_then(|script| script.run(caught));
            assert!(result.is_none(), "{checkpoint} completed");
            assert!(caught.has_terminated(), "{checkpoint} did not terminate");
            assert!(
                TERMINATE_AT.with(|at| at.replace(None)).is_none(),
                "checkpoint was not reached"
            );
            assert_eq!(
                NATIVE_CROSSINGS.with(std::cell::Cell::get) - before,
                expected_calls,
                "{checkpoint}"
            );
            caught.cancel_terminate_execution();
            caught.reset();
        }
        assert_eq!(
            run(scope, "String(__getCollectionRecord(collectionObject))"),
            "undefined"
        );
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn get_attribute_first_match_reentrant_and_utf16_control() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<body><div id=a DATA-X='parsed'></div></body>",
        );
        assert_eq!(
            run(
                scope,
                r"(() => {
            const e = document.getElementById('a');
            const first = e.getAttribute('DATA-X');
            const arg = { toString() { e.setAttribute('data-x', 'during'); return 'DATA-X'; } };
            const converted = e.getAttribute(arg);
            const lone = String.fromCharCode(0xd800);
            e.setAttribute('data-u', lone); const attr = e.getAttributeNode('data-u');
            const units = e.getAttribute('data-u').charCodeAt(0);
            attr.value = 'changed'; const attached = e.getAttribute('data-u');
            e.setAttributeNS('urn:a','p:shared','first');
            e.setAttributeNS('urn:b','p:shared','second');
            const before = e.getAttribute('p:shared');
            e.removeAttributeNS('urn:a','shared'); const after = e.getAttribute('p:shared');
            const svg = document.createElementNS('http://www.w3.org/2000/svg','svg');
            svg.setAttribute('viewBox','x');
            return JSON.stringify([first, converted, units, attached, before, after, svg.getAttribute('viewBox'), svg.getAttribute('viewbox')]);
        })()"
            ),
            r#"["parsed","during",55296,"changed","first","second","x",null]"#
        );
        reset();
    }
    clear_interface_records(isolate);
}

/// The unmodified Chrome probe and immutable receipt are compared leaf by leaf.
#[test]
fn get_attribute_matches_chrome158_stable_control() {
    use sha2::{Digest, Sha256};
    let probe = include_str!("get_attribute_stable_probe.js");
    let receipt: serde_json::Value =
        serde_json::from_str(include_str!("get_attribute_chrome158_0_8127_88.json")).unwrap();
    assert_eq!(receipt["channel"], "Stable");
    assert_eq!(receipt["platform"], "mac-arm64");
    assert_eq!(receipt["version"], "158.0.8127.88");
    assert_eq!(receipt["runtime"]["product"], "Chrome/158.0.8127.88");
    assert_eq!(receipt["runtime"]["jsVersion"], "15.8.62.31");
    assert_eq!(
        receipt["runtime"]["revision"],
        "@0cefb18236a23db1ebb6b2bc040fbbaf8cbe759e"
    );
    assert_eq!(
        receipt["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    let hash = format!("{:x}", Sha256::digest(probe.as_bytes()));
    assert_eq!(
        hash,
        "4741387fbf7dc3b74261d1a392c1dc0530287b839dbd169fc53bee6fe899113b"
    );
    assert_eq!(receipt["probeSha256"], hash);
    let expression = format!("({probe})()");
    let actual = crate::browser_env::reference_target::probe_harness::run(&expression);
    let mut differences = Vec::new();
    crate::browser_env::reference_target::probe_harness::differences(
        "result",
        &actual,
        &receipt["result"],
        &mut differences,
    );
    assert!(
        differences.is_empty(),
        "Chrome getAttribute differences:\n{}",
        differences.join("\n")
    );
}

struct TagNameRawGuard(bool);
impl TagNameRawGuard {
    fn new(force: bool) -> Self {
        Self(TAG_NAME_FORCE_RAW.with(|value| value.replace(force)))
    }
}
impl Drop for TagNameRawGuard {
    fn drop(&mut self) {
        TAG_NAME_FORCE_RAW.with(|value| value.set(self.0));
    }
}

#[test]
fn tag_name_raw_and_direct_pending_mutation_reaction_and_gc() {
    fn object<'s>(scope: &mut v8::PinScope<'s, '_>, source: &str) -> v8::Local<'s, v8::Object> {
        let source = v8::String::new(scope, source).unwrap();
        let value = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        v8::Local::<v8::Object>::try_from(value).unwrap()
    }
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, "<body><main id=root></main></body>");
        let mut outcomes = Vec::new();
        for (index, raw) in [false, true].into_iter().enumerate() {
            let _guard = TagNameRawGuard::new(raw);
            let setup = format!(
                r"(() => {{
                globalThis.ntReactions = 0; globalThis.ntRecords = 0;
                globalThis.ntObserver = new MutationObserver(records => ntRecords += records.length); ntObserver.observe(document.getElementById('root'), {{ childList: true }});
                customElements.define('x-tag-name-{index}', class extends HTMLElement {{ connectedCallback() {{ ntReactions++; }} }});
                globalThis.ntPending = document.createElement('x-tag-name-{index}');
                (() => {{ const doc = document.implementation.createHTMLDocument('foreign'); globalThis.ntReceiver = doc.createElement('div'); }})();
                globalThis.ntGetter = Object.getOwnPropertyDescriptor(Element.prototype, 'tagName').get;
                return 'ready';
            }})()"
            );
            assert_eq!(run(scope, &setup), "ready");
            let (root, custom, node, document) = {
                v8::scope!(let inner, scope);
                let root = object(inner, "document.getElementById('root')");
                let custom = object(inner, "ntPending");
                let node = object(inner, "ntReceiver");
                let document = object(inner, "ntReceiver.ownerDocument");
                assert_ne!(
                    tagged_owner(inner, node).flatten().unwrap(),
                    DOM_ID.with(std::cell::Cell::get)
                );
                (
                    handle_of(inner, root).unwrap(),
                    handle_of(inner, custom).unwrap(),
                    v8::Weak::new(inner, node),
                    v8::Weak::new(inner, document),
                )
            };
            scope.low_memory_notification();
            assert!(
                !node.is_empty() && !document.is_empty(),
                "foreign owner must be live while held"
            );
            with_tree_mut(|tree| tree.append_child(root, custom));
            let direct_before = TAG_NAME_DIRECT_CALLS.with(std::cell::Cell::get);
            let raw_before = TAG_NAME_RAW_CALLS.with(std::cell::Cell::get);
            let state = run(scope, "JSON.stringify([ntReactions, ntRecords, ntGetter.call(ntReceiver), ntReactions, ntRecords])");
            assert_eq!(
                TAG_NAME_DIRECT_CALLS.with(std::cell::Cell::get) - direct_before,
                usize::from(!raw)
            );
            assert_eq!(
                TAG_NAME_RAW_CALLS.with(std::cell::Cell::get) - raw_before,
                usize::from(raw)
            );
            scope.perform_microtask_checkpoint();
            let after = run(scope, "JSON.stringify([ntReactions, ntRecords])");
            outcomes.push((state, after));
            run(
                scope,
                "ntObserver.disconnect(); ntReceiver = null; ntPending = null; 'released'",
            );
            {
                v8::scope!(let inner, scope);
                flush_ownership(inner);
            }
            for _ in 0..3 {
                scope.low_memory_notification();
            }
            sweep_collected_documents();
            assert!(node.is_empty(), "foreign node must be collectable");
            assert!(document.is_empty(), "foreign owner must be collectable");
        }
        assert_eq!(
            outcomes[0], outcomes[1],
            "accessors changed pending mutation/reaction state"
        );
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn tag_name_raw_and_direct_match_brand_realm_adoption_and_utf16() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let root = v8::Context::new(scope, Default::default());
        let child = v8::Context::new(scope, Default::default());
        let token = v8::String::new(scope, "tag-name-origin").unwrap();
        root.set_security_token(token.into());
        child.set_security_token(token.into());
        for context in [root, child] {
            let scope = &mut v8::ContextScope::new(scope, context);
            crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body>");
        }
        let scope = &mut v8::ContextScope::new(scope, root);
        let global = root.global(scope);
        let key = v8::String::new(scope, "tagPeer").unwrap();
        let child_global = child.global(scope);
        global.set(scope, key.into(), child_global.into());
        let document_key = v8::String::new(scope, "document").unwrap();
        let document = global
            .get(scope, document_key.into())
            .unwrap()
            .to_object(scope)
            .unwrap();
        let (_dom, _) = enter_node(scope, document);
        let handle =
            with_tree_mut(|tree| tree.create_element_units(&[b'a' as u16, 0xd800])).unwrap();
        let strange = wrap(scope, handle);
        let key = v8::String::new(scope, "tagStrange").unwrap();
        global.set(scope, key.into(), strange.into());
        assert_eq!(
            run(
                scope,
                r#"(() => {
            globalThis.tagForeign = tagPeer.document.createElement('span');
            globalThis.tagSvg = document.createElementNS('http://www.w3.org/2000/svg','x:linearGradient');
            globalThis.tagMath = document.createElementNS('http://www.w3.org/1998/Math/MathML','math');
            globalThis.tagXml = document.implementation.createDocument(null, 'MixedCase').documentElement;
            return 'ready';
        })()"#
            ),
            "ready"
        );
        let probe = r#"(() => {
            const own = Object.getOwnPropertyDescriptor(Element.prototype, 'tagName').get;
            const peer = Object.getOwnPropertyDescriptor(tagPeer.Element.prototype, 'tagName').get;
            const err = x => { try { own.call(x); return 'NO ERROR'; } catch(e) { return e.name + ':' + e.message; } };
            return JSON.stringify([own.call(tagForeign), peer.call(tagForeign), own.call(tagSvg),
              own.call(tagMath), own.call(tagXml), Array.from({length: tagStrange.tagName.length}, (_,i) => tagStrange.tagName.charCodeAt(i)),
              err({}), err(document), err(new Proxy(tagForeign, {}))]);
        })()"#;
        let mut results = Vec::new();
        for raw in [false, true] {
            let _guard = TagNameRawGuard::new(raw);
            RAW_VIEWS.with(|views| views.borrow_mut().1.clear());
            let direct = TAG_NAME_DIRECT_CALLS.with(std::cell::Cell::get);
            let raw_calls = TAG_NAME_RAW_CALLS.with(std::cell::Cell::get);
            let built = RAW_VIEWS_BUILT.with(std::cell::Cell::get);
            results.push(run(scope, probe));
            assert!(if raw {
                TAG_NAME_RAW_CALLS.with(std::cell::Cell::get) > raw_calls
            } else {
                TAG_NAME_DIRECT_CALLS.with(std::cell::Cell::get) > direct
            });
            if !raw {
                assert_eq!(RAW_VIEWS_BUILT.with(std::cell::Cell::get), built);
            }
            scope.low_memory_notification();
            results.push(run(scope, probe));
        }
        assert_eq!(results[0], results[1]);
        assert_eq!(results[0], results[2]);
        assert_eq!(results[2], results[3]);
        assert_eq!(run(scope, "document.adoptNode(tagForeign); 'ok'"), "ok");
        let direct = {
            let _guard = TagNameRawGuard::new(false);
            run(scope, probe)
        };
        let raw = {
            let _guard = TagNameRawGuard::new(true);
            run(scope, probe)
        };
        assert_eq!(direct, raw);
        assert_eq!(direct, results[0]);
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn tag_name_raw_and_direct_independent_context_match_chrome158_control() {
    use sha2::{Digest, Sha256};
    let probe = include_str!("tag_name_stable_chrome_probe.js");
    let receipt: serde_json::Value =
        serde_json::from_str(include_str!("tag_name_chrome158_0_8127_88.json")).unwrap();
    assert_eq!(receipt["channel"], "Stable");
    assert_eq!(receipt["version"], "158.0.8127.88");
    assert_eq!(receipt["runtime"]["product"], "Chrome/158.0.8127.88");
    assert_eq!(receipt["runtime"]["jsVersion"], "15.8.62.31");
    assert_eq!(
        receipt["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let parent = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, parent);
        crate::browser_env::install_with_html_checked(scope, "<!doctype html><body></body>");
        let child = v8::Context::new(scope, Default::default());
        child.set_security_token(parent.get_security_token(scope));
        let child_global = {
            let inner = &mut v8::ContextScope::new(scope, child);
            crate::browser_env::install_independent_html_checked(
                inner,
                "<!doctype html><body>child</body>",
            );
            child.global(inner)
        };
        let parent_global = scope.get_current_context().global(scope);
        let key = v8::String::new(scope, "__oracleTagChildWindow").unwrap();
        parent_global.set(scope, key.into(), child_global.into());
        assert_eq!(run(scope, "JSON.stringify([typeof __oracleTagChildWindow.Element, typeof __oracleTagChildWindow.TypeError, __oracleTagChildWindow.Element !== Element, __oracleTagChildWindow.document !== document])"), "[\"function\",\"function\",true,true]");
        let expression = format!("JSON.stringify(({probe})(__oracleTagChildWindow))");
        let mut outcomes = Vec::new();
        let mut errors = Vec::new();
        for raw in [true, false] {
            let _guard = TagNameRawGuard::new(raw);
            let direct_before = TAG_NAME_DIRECT_CALLS.with(std::cell::Cell::get);
            let raw_before = TAG_NAME_RAW_CALLS.with(std::cell::Cell::get);
            let actual: serde_json::Value = serde_json::from_str(&run(scope, &expression)).unwrap();
            let direct = TAG_NAME_DIRECT_CALLS.with(std::cell::Cell::get) - direct_before;
            let raw_calls = TAG_NAME_RAW_CALLS.with(std::cell::Cell::get) - raw_before;
            assert!(
                if raw {
                    raw_calls > 0 && direct == 0
                } else {
                    direct > 0 && raw_calls == 0
                },
                "the intended path must run"
            );
            let mut differences = Vec::new();
            crate::browser_env::reference_target::probe_harness::differences(
                "result",
                &actual,
                &receipt["result"],
                &mut differences,
            );
            errors.extend(
                differences
                    .into_iter()
                    .map(|difference| format!("raw={raw}: {difference}")),
            );
            outcomes.push(actual);
        }
        assert_eq!(
            outcomes[0], outcomes[1],
            "raw and direct tagName probes differ"
        );
        assert!(
            errors.is_empty(),
            "Chrome tagName differences:\n{}",
            errors.join("\n")
        );
        reset();
    }
    clear_interface_records(isolate);
}

macro_rules! epoch_foreign_extra_argument_gc_control {
    ($test:ident, $slow:ident, $overloads:ident, $args:ident, $fast_calls:ident) => {
        #[test]
        fn $test() {
            fn object<'s>(scope: &mut v8::PinScope<'s, '_>, source: &str) -> v8::Local<'s, v8::Object> {
                let source = v8::String::new(scope, source).unwrap();
                let value = v8::Script::compile(scope, source, None).unwrap().run(scope).unwrap();
                v8::Local::<v8::Object>::try_from(value).unwrap()
            }
            tests::init_v8();
            let isolate = &mut crate::browser_env::tests::new_isolate();
            {
                v8::scope!(let scope, isolate);
                let context = v8::Context::new(scope, Default::default());
                let scope = &mut v8::ContextScope::new(scope, context);
                crate::browser_env::install_with_html_checked(scope, "<body><main id=root></main>");
                let global = scope.get_current_context().global(scope);
                let template = fast_method_template(scope, "__extraEpoch", $slow, &$overloads, $args.as_ptr());
                let function = template.get_function(scope).unwrap();
                let key = v8::String::new(scope, "__extraEpoch").unwrap();
                function.set_name(key);
                global.set(scope, key.into(), function.into());
                let gc = v8::Function::new(scope, force_epoch_gc).unwrap();
                let key = v8::String::new(scope, "__forceExtraGc").unwrap();
                global.set(scope, key.into(), gc.into());
                assert_eq!(run(scope, r"(() => {
                    globalThis.__extraReactionCount = 0;
                    customElements.define('x-epoch-extra-owner', class extends HTMLElement {
                        connectedCallback() {
                            globalThis.__extraForeignNode = null;
                            __forceExtraGc();
                            __extraReactionCount++;
                        }
                    });
                    globalThis.__extraPending = document.createElement('x-epoch-extra-owner');
                    (() => { const foreign = document.implementation.createHTMLDocument('foreign');
                        globalThis.__extraForeignNode = foreign.createElement('div'); })();
                    globalThis.__extraCall = function(arg) { return __extraEpoch(arg); };
                    %PrepareFunctionForOptimization(__extraCall);
                    __extraCall({});
                    %OptimizeFunctionOnNextCall(__extraCall);
                    __extraCall({});
                    return 'ready';
                })()"), "ready");
                let expected = run(scope, "String(__extraEpoch())");
                let (root, custom, probe) = {
                    v8::scope!(let inner, scope);
                    let root = object(inner, "document.getElementById('root')");
                    let custom = object(inner, "__extraPending");
                    let node = object(inner, "__extraForeignNode");
                    let document = object(inner, "__extraForeignNode.ownerDocument");
                    assert_ne!(tagged_owner(inner, node).flatten().unwrap(), DOM_ID.with(std::cell::Cell::get), "extra argument must belong to a different document");
                    (handle_of(inner, root).unwrap(), handle_of(inner, custom).unwrap(), EpochGcProbe {
                        document: v8::Weak::new(inner, document), node: v8::Weak::new(inner, node), observation: None, calls: 0,
                    })
                };
                EPOCH_GC_PROBE.with(|state| *state.borrow_mut() = Some(probe));
                let _probe_guard = EpochGcProbeGuard;
                scope.low_memory_notification();
                EPOCH_GC_PROBE.with(|state| {
                    let state = state.borrow();
                    let probe = state.as_ref().unwrap();
                    assert!(!probe.node.is_empty() && !probe.document.is_empty(), "foreign argument must be live before call");
                });
                with_tree_mut(|tree| tree.append_child(root, custom));
                let fast_before = $fast_calls.with(std::cell::Cell::get);
                PROFILE_NATIVE_ENTRIES.with(|entries| *entries.borrow_mut() = Some(HashMap::new()));
                {
                    v8::scope!(let inner, scope);
                    assert_eq!(run(inner, "String(__extraCall(__extraForeignNode))"), expected);
                }
                let rows = take_native_entry_profile();
                let slow_calls: usize = rows.iter().filter(|(name, _)| name.ends_with(concat!("::", stringify!($slow)))).map(|(_, count)| count).sum();
                assert_eq!(slow_calls, 1, "extra argument must enter the slow callback: {rows:?}");
                assert_eq!($fast_calls.with(std::cell::Cell::get), fast_before, "extra argument must not enter fast callback");
                assert_eq!(run(scope, "String(__extraReactionCount)"), "1");
                EPOCH_GC_PROBE.with(|state| {
                    let state = state.borrow();
                    let probe = state.as_ref().unwrap();
                    assert_eq!(probe.calls, 1, "reaction did not force GC");
                    assert_eq!(probe.observation, Some((true, true)), "foreign argument or owner collected during callback");
                });
                {
                    v8::scope!(let inner, scope);
                    flush_ownership(inner);
                }
                for _ in 0..3 { scope.low_memory_notification(); }
                sweep_collected_documents();
                let probe = EPOCH_GC_PROBE.with(|state| state.borrow_mut().take().unwrap());
                assert!(probe.node.is_empty(), "foreign argument must be collectable after callback");
                assert!(probe.document.is_empty(), "foreign owner must be collectable after callback");
                reset();
            }
            clear_interface_records(isolate);
        }
    };
}

epoch_foreign_extra_argument_gc_control!(
    cssom_epoch_foreign_extra_argument_gc,
    cssom_epoch,
    FAST_CSSOM_EPOCH_OVERLOADS,
    FAST_CSSOM_EPOCH_ARGS,
    FAST_CSSOM_EPOCH_CALLS
);
epoch_foreign_extra_argument_gc_control!(
    style_state_epoch_foreign_extra_argument_gc,
    style_state_epoch,
    FAST_STYLE_STATE_EPOCH_OVERLOADS,
    FAST_STYLE_STATE_EPOCH_ARGS,
    FAST_STYLE_STATE_EPOCH_CALLS
);
epoch_foreign_extra_argument_gc_control!(
    cssom_structure_epoch_foreign_extra_argument_gc,
    cssom_structure_epoch,
    FAST_CSSOM_STRUCTURE_EPOCH_OVERLOADS,
    FAST_CSSOM_STRUCTURE_EPOCH_ARGS,
    FAST_CSSOM_STRUCTURE_EPOCH_CALLS
);

#[test]
fn selector_receiver_edges_match_chrome158_independent_context() {
    use sha2::{Digest, Sha256};
    let probe = include_str!("selector_receiver_edge_probe.js");
    let collector = include_str!("selector_receiver_edge_recorded_collector.mjs");
    assert_eq!(
        format!("{:x}", Sha256::digest(collector.as_bytes())),
        "1f4ac36ffc524d31a203ec617f80b170e001c00f6c3b56a5fba55a9040f7ecb4"
    );
    let bytes = include_str!("selector_receiver_edge_chrome158.json");
    assert_eq!(
        format!("{:x}", Sha256::digest(probe.as_bytes())),
        "abb9efbc3d02e7fcd5feca6309f5b26b92292a4c26749eed96d711ca1af31e90"
    );
    assert_eq!(
        format!("{:x}", Sha256::digest(bytes.as_bytes())),
        "1168aa915dcbaef52a0513863e3260e6888b55983df84872ca8cf9f7614d8127"
    );
    let receipt: serde_json::Value = serde_json::from_str(bytes).unwrap();
    assert_eq!(receipt["channel"], "Stable");
    assert_eq!(receipt["platform"], "mac-arm64");
    assert_eq!(receipt["version"], "158.0.8127.88");
    assert_eq!(receipt["runtime"]["product"], "Chrome/158.0.8127.88");
    assert_eq!(receipt["runtime"]["jsVersion"], "15.8.62.31");
    assert_eq!(
        receipt["runtime"]["revision"],
        "@0cefb18236a23db1ebb6b2bc040fbbaf8cbe759e"
    );
    assert_eq!(
        receipt["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        receipt["probeSha256"],
        "abb9efbc3d02e7fcd5feca6309f5b26b92292a4c26749eed96d711ca1af31e90"
    );
    assert_eq!(
        receipt["collectorSha256"],
        "1f4ac36ffc524d31a203ec617f80b170e001c00f6c3b56a5fba55a9040f7ecb4"
    );
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let parent = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, parent);
        crate::browser_env::install_with_html_checked(scope, "<!doctype html><body></body>");
        let child = v8::Context::new(scope, Default::default());
        child.set_security_token(parent.get_security_token(scope));
        let child_global = {
            let inner = &mut v8::ContextScope::new(scope, child);
            crate::browser_env::install_independent_html_checked(
                inner,
                "<!doctype html><body>child</body>",
            );
            child.global(inner)
        };
        let key = v8::String::new(scope, "__edgeChildWindow").unwrap();
        scope
            .get_current_context()
            .global(scope)
            .set(scope, key.into(), child_global.into());
        assert_eq!(run(scope, "JSON.stringify([typeof __edgeChildWindow.Element, typeof __edgeChildWindow.TypeError, __edgeChildWindow.Element !== Element])"), "[\"function\",\"function\",true]");
        let actual: serde_json::Value = serde_json::from_str(&run(
            scope,
            &format!("JSON.stringify(({probe})(__edgeChildWindow))"),
        ))
        .unwrap();
        let mut differences = Vec::new();
        crate::browser_env::reference_target::probe_harness::differences(
            "result",
            &actual,
            &receipt["result"],
            &mut differences,
        );
        assert!(
            differences.is_empty(),
            "Chrome selector edge differences:\n{}",
            differences.join("\n")
        );
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn selector_coercion_hostile_matches_chrome158_independent_context() {
    use sha2::{Digest, Sha256};
    let probe = include_str!("selector_coercion_hostile_probe.js");
    let bytes = include_str!("selector_coercion_hostile_chrome158.json");
    assert_eq!(
        format!("{:x}", Sha256::digest(probe.as_bytes())),
        "42a4ad239bfa9bf76b8f57b5f1e0ea7198efaf72e883b943e80ee618539b8d0d"
    );
    assert_eq!(
        format!("{:x}", Sha256::digest(bytes.as_bytes())),
        "7f9b4e60566a3736980193e4605b855fa775cf5ab742cd58f4b5bdde1195487a"
    );
    let receipt: serde_json::Value = serde_json::from_str(bytes).unwrap();
    assert_eq!(receipt["channel"], "Stable");
    assert_eq!(receipt["platform"], "mac-arm64");
    assert_eq!(receipt["version"], "158.0.8127.88");
    assert_eq!(receipt["runtime"]["product"], "Chrome/158.0.8127.88");
    assert_eq!(receipt["runtime"]["jsVersion"], "15.8.62.31");
    assert_eq!(
        receipt["runtime"]["revision"],
        "@0cefb18236a23db1ebb6b2bc040fbbaf8cbe759e"
    );
    assert_eq!(
        receipt["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        receipt["probeSha256"],
        "42a4ad239bfa9bf76b8f57b5f1e0ea7198efaf72e883b943e80ee618539b8d0d"
    );
    let collector = include_str!("selector_coercion_hostile_collector.mjs");
    assert_eq!(
        format!("{:x}", Sha256::digest(collector.as_bytes())),
        "9a6fc4ac7b1a97a114c57c9eb1177698116b7ce59b7895af32176e5353e51222"
    );
    assert_eq!(
        receipt["collectorSha256"],
        "9a6fc4ac7b1a97a114c57c9eb1177698116b7ce59b7895af32176e5353e51222"
    );
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let parent = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, parent);
        crate::browser_env::install_with_html_checked(scope, "<!doctype html><body></body>");
        let child = v8::Context::new(scope, Default::default());
        child.set_security_token(parent.get_security_token(scope));
        let child_global = {
            let inner = &mut v8::ContextScope::new(scope, child);
            crate::browser_env::install_independent_html_checked(
                inner,
                "<!doctype html><body>child</body>",
            );
            child.global(inner)
        };
        let key = v8::String::new(scope, "__edgeChildWindow").unwrap();
        scope
            .get_current_context()
            .global(scope)
            .set(scope, key.into(), child_global.into());
        assert_eq!(run(scope, "JSON.stringify([typeof __edgeChildWindow.Element, typeof __edgeChildWindow.TypeError, __edgeChildWindow.Element !== Element])"), "[\"function\",\"function\",true]");
        let actual: serde_json::Value = serde_json::from_str(&run(
            scope,
            &format!("JSON.stringify(({probe})(__edgeChildWindow))"),
        ))
        .unwrap();
        let mut differences = Vec::new();
        crate::browser_env::reference_target::probe_harness::differences(
            "result",
            &actual,
            &receipt["result"],
            &mut differences,
        );
        assert!(
            differences.is_empty(),
            "Chrome selector hostile-coercion differences:\n{}",
            differences.join("\n")
        );
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn form_pseudo_rewrite_handles_reaction_adopting_receiver() {
    fn object<'s>(scope: &mut v8::PinScope<'s, '_>, source: &str) -> v8::Local<'s, v8::Object> {
        let source = v8::String::new(scope, source).unwrap();
        let value = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        v8::Local::<v8::Object>::try_from(value).unwrap()
    }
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
        assert_eq!(
            run(
                scope,
                r"(() => {
            globalThis.__pseudoTrace = [];
            globalThis.__pseudoForeign = document.implementation.createHTMLDocument('foreign');
            globalThis.__pseudoHost = document.createElement('div');
            __pseudoHost.innerHTML = '<input type=checkbox checked>';
            globalThis.__pseudoTarget = __pseudoHost.firstElementChild;
            document.body.append(__pseudoHost);
            customElements.define('x-pseudo-adopt-reaction', class extends HTMLElement {
                connectedCallback() {
                    __pseudoTrace.push('reaction');
                    __pseudoForeign.adoptNode(__pseudoHost);
                }
            });
            globalThis.__pseudoPending = document.createElement('x-pseudo-adopt-reaction');
            return 'ready';
        })()"
            ),
            "ready"
        );
        let (root, pending) = {
            v8::scope!(let inner, scope);
            let root = object(inner, "document.getElementById('root')");
            let pending = object(inner, "__pseudoPending");
            (
                handle_of(inner, root).unwrap(),
                handle_of(inner, pending).unwrap(),
            )
        };
        with_tree_mut(|tree| tree.append_child(root, pending));
        let actual = run(
            scope,
            r"(() => {
            __pseudoTrace.push('query-start');
            const result = __pseudoHost.querySelector(':checked');
            __pseudoTrace.push('query-end');
            return JSON.stringify([result === __pseudoTarget, __pseudoHost.ownerDocument === __pseudoForeign, __pseudoTrace]);
        })()",
        );
        assert_eq!(
            actual,
            r#"[true,true,["query-start","reaction","query-end"]]"#
        );
        reset();
    }
    clear_interface_records(isolate);
}

struct SelectorRewriteHookGuard;
impl Drop for SelectorRewriteHookGuard {
    fn drop(&mut self) {
        SELECTOR_REWRITE_TEST_HOOK.with(|hook| {
            hook.borrow_mut().take();
        });
    }
}
#[test]
fn selector_owner_rewrite_repeated_adoption_is_bounded_and_recovers() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, "<body><div id=target></div></body>");
        assert_eq!(
            run(
                scope,
                r"(() => {
            globalThis.target = document.getElementById('target');
            globalThis.docA = document;
            globalThis.docB = document.implementation.createHTMLDocument('foreign');
            globalThis.moves = 0;
            globalThis.rewriteHook = function() {
                (target.ownerDocument === docA ? docB : docA).adoptNode(target);
                moves++;
            };
            return 'ready';
        })()"
            ),
            "ready"
        );
        let global = scope.get_current_context().global(scope);
        let key = v8::String::new(scope, "rewriteHook").unwrap();
        let hook =
            v8::Local::<v8::Function>::try_from(global.get(scope, key.into()).unwrap()).unwrap();
        SELECTOR_REWRITE_TEST_HOOK
            .with(|slot| *slot.borrow_mut() = Some(v8::Global::new(scope, hook)));
        let guard = SelectorRewriteHookGuard;
        let result = run(
            scope,
            r"(() => {
            try { target.matches(':not(.missing)'); return 'unexpected success'; }
            catch (e) { return e.name + ':' + e.message; }
        })()",
        );
        assert_eq!(result, "RangeError:Selector owner rewrite budget exceeded");
        assert_eq!(
            run(scope, "String(moves)"),
            SELECTOR_OWNER_REWRITE_LIMIT.to_string()
        );
        drop(guard);
        assert_eq!(
            run(scope, "String(target.matches(':not(.missing)'))"),
            "true"
        );
        assert_eq!(run(scope, "String(document.nodeType)"), "9");
        assert_eq!(
            run(
                scope,
                r"(() => {
            docA.adoptNode(target); globalThis.roundTrips = 0;
            globalThis.rewriteHook = function() {
                roundTrips++;
                if (roundTrips === 1) { docB.adoptNode(target); docA.adoptNode(target); }
            };
            return 'ready';
        })()"
            ),
            "ready"
        );
        let global = scope.get_current_context().global(scope);
        let key = v8::String::new(scope, "rewriteHook").unwrap();
        let hook =
            v8::Local::<v8::Function>::try_from(global.get(scope, key.into()).unwrap()).unwrap();
        SELECTOR_REWRITE_TEST_HOOK
            .with(|slot| *slot.borrow_mut() = Some(v8::Global::new(scope, hook)));
        let guard = SelectorRewriteHookGuard;
        assert_eq!(
            run(scope, "String(target.matches(':not(.missing)'))"),
            "true"
        );
        assert_eq!(run(scope, "String(roundTrips)"), "2");
        drop(guard);
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn pseudo_reaction_matches_chrome158_independent_context() {
    use sha2::{Digest, Sha256};
    let probe = include_str!("pseudo_reaction_stable_probe.js");
    let collector = include_str!("pseudo_reaction_stable_collector.mjs");
    let bytes = include_str!("pseudo_reaction_stable_chrome158.json");
    assert_eq!(
        format!("{:x}", Sha256::digest(probe.as_bytes())),
        "12aecb28903a9562bc8b461e07fa043147704cd3b25a5276c7e03588b78f44a8"
    );
    assert_eq!(
        format!("{:x}", Sha256::digest(collector.as_bytes())),
        "305b98b1afacc66d71e9ce070c9b550000cb44acdc68f962efb2a67d8e196626"
    );
    assert_eq!(
        format!("{:x}", Sha256::digest(bytes.as_bytes())),
        "7ad031fe1adfb1f8e6bda7c20ab3c1e98f50dc334211661bcc22889ba822fa7f"
    );
    let receipt: serde_json::Value = serde_json::from_str(bytes).unwrap();
    assert_eq!(receipt["channel"], "Stable");
    assert_eq!(receipt["platform"], "mac-arm64");
    assert_eq!(receipt["version"], "158.0.8127.88");
    assert_eq!(receipt["runtime"]["product"], "Chrome/158.0.8127.88");
    assert_eq!(receipt["runtime"]["jsVersion"], "15.8.62.31");
    assert_eq!(
        receipt["runtime"]["revision"],
        "@0cefb18236a23db1ebb6b2bc040fbbaf8cbe759e"
    );
    assert_eq!(
        receipt["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        receipt["probeSha256"],
        "12aecb28903a9562bc8b461e07fa043147704cd3b25a5276c7e03588b78f44a8"
    );
    assert_eq!(
        receipt["collectorSha256"],
        "305b98b1afacc66d71e9ce070c9b550000cb44acdc68f962efb2a67d8e196626"
    );
    tests::init_v8();
    assert_eq!(v8::V8::get_version(), "15.8.62.31-rusty");
    let isolate = &mut crate::browser_env::tests::new_isolate();
    isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
    {
        v8::scope!(let scope, isolate);
        let parent = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, parent);
        crate::browser_env::install_with_html_checked(scope, "<!doctype html><body></body>");
        let child = v8::Context::new(scope, Default::default());
        child.set_security_token(parent.get_security_token(scope));
        let child_global = {
            let inner = &mut v8::ContextScope::new(scope, child);
            crate::browser_env::install_independent_html_checked(
                inner,
                "<!doctype html><body>child</body>",
            );
            child.global(inner)
        };
        let key = v8::String::new(scope, "__pseudoChildWindow").unwrap();
        scope
            .get_current_context()
            .global(scope)
            .set(scope, key.into(), child_global.into());
        assert_eq!(run(scope, "JSON.stringify([typeof __pseudoChildWindow.Element, __pseudoChildWindow.Element !== Element, __pseudoChildWindow.document !== document])"), "[\"function\",true,true]");
        let expression =
            format!("Promise.resolve(({probe})(__pseudoChildWindow)).then(JSON.stringify)");
        v8::tc_scope!(let caught, scope);
        let source = v8::String::new(caught, &expression).unwrap();
        let promise = v8::Script::compile(caught, source, None)
            .and_then(|script| script.run(caught))
            .and_then(|value| v8::Local::<v8::Promise>::try_from(value).ok())
            .expect("pseudo probe must return a promise");
        for _ in 0..100 {
            caught.perform_microtask_checkpoint();
            if promise.state() != v8::PromiseState::Pending {
                break;
            }
        }
        assert_ne!(
            promise.state(),
            v8::PromiseState::Pending,
            "probe did not settle after 100 microtask checkpoints"
        );
        let value = promise.result(caught).to_rust_string_lossy(caught);
        assert_eq!(
            promise.state(),
            v8::PromiseState::Fulfilled,
            "probe rejected: {value}"
        );
        let actual: serde_json::Value = serde_json::from_str(&value).unwrap();
        let mut differences = Vec::new();
        crate::browser_env::reference_target::probe_harness::differences(
            "result",
            &actual,
            &receipt["result"],
            &mut differences,
        );
        assert!(
            differences.is_empty(),
            "Chrome pseudo reaction differences:\n{}",
            differences.join("\n")
        );
        reset();
    }
    clear_interface_records(isolate);
}

thread_local! {
    static PSEUDO_REENTRY_CLASSIFIED: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

// Test-only direct V8 callback: observe classifier progress without triggering another DOM wrapper.
fn mark_pseudo_reentry(
    _scope: &mut v8::PinScope,
    _: v8::FunctionCallbackArguments,
    _: v8::ReturnValue,
) {
    let classified = form_pseudo::CLASSIFIED.with(std::cell::Cell::get);
    PSEUDO_REENTRY_CLASSIFIED.with(|seen| seen.set(Some(classified)));
}

#[path = "selector_projection_reentry_draft_tests.rs"]
mod selector_projection_reentry_draft_tests;

#[test]
fn form_pseudo_reaction_changes_checked_state_on_same_owner_during_projection() {
    fn object<'s>(scope: &mut v8::PinScope<'s, '_>, source: &str) -> v8::Local<'s, v8::Object> {
        let source = v8::String::new(scope, source).unwrap();
        let value = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        v8::Local::<v8::Object>::try_from(value).unwrap()
    }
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
        let key = v8::String::new(scope, "__markPseudoProjection").unwrap();
        global.set(scope, key.into(), mark.into());
        assert_eq!(
            run(
                scope,
                r"(() => {
            globalThis.__stateTrace = [];
            globalThis.__stateHost = document.createElement('div');
            __stateHost.innerHTML = '<input type=checkbox checked><input type=checkbox>';
            globalThis.__stateFirst = __stateHost.firstElementChild;
            globalThis.__stateSecond = __stateFirst.nextElementSibling;
            document.body.append(__stateHost);
            customElements.define('x-pseudo-state-reaction', class extends HTMLElement {
                connectedCallback() {
                    __markPseudoProjection();
                    __stateTrace.push('reaction');
                    __stateFirst.checked = false;
                    __stateSecond.checked = true;
                }
            });
            globalThis.__statePending = document.createElement('x-pseudo-state-reaction');
            return 'ready';
        })()"
            ),
            "ready"
        );
        let (root, pending) = {
            v8::scope!(let inner, scope);
            let root = object(inner, "document.getElementById('root')");
            let pending = object(inner, "__statePending");
            (
                handle_of(inner, root).unwrap(),
                handle_of(inner, pending).unwrap(),
            )
        };
        PSEUDO_REENTRY_CLASSIFIED.with(|seen| seen.set(None));
        with_tree_mut(|tree| tree.append_child(root, pending));
        let before = form_pseudo::CLASSIFIED.with(std::cell::Cell::get);
        let actual = run(
            scope,
            r"(() => {
            __stateTrace.push('query-start');
            const first = __stateHost.querySelector(':checked');
            __stateTrace.push('query-end');
            const fresh = __stateHost.querySelector(':checked');
            return JSON.stringify([first === __stateSecond, first === fresh,
              __stateHost.ownerDocument === document, __stateFirst.checked,
              __stateSecond.checked, __stateTrace]);
        })()",
        );
        let at_reaction = PSEUDO_REENTRY_CLASSIFIED
            .with(|seen| seen.replace(None))
            .expect("reaction must mark classification");
        assert!(
            at_reaction > before,
            "reaction occurred before form pseudo classification started"
        );
        assert_eq!(
            actual,
            r#"[true,true,true,false,true,["query-start","reaction","query-end"]]"#
        );
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn form_pseudo_valid_classifier_does_not_invoke_guest_prototype_setter() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, "<!doctype html><body></body>");
        let result = run(
            scope,
            r"(() => {
            const host = document.createElement('div');
            const input = document.createElement('input');
            host.append(input); document.body.append(host);
            const foreign = document.implementation.createHTMLDocument('foreign');
            const define = Object.defineProperty;
            const descriptor = Object.getOwnPropertyDescriptor(Object.prototype, 'valid');
            const hasOwn = Object.prototype.hasOwnProperty;
            let armed = false, hits = 0;
            try {
                define(Object.prototype, 'valid', { configurable: true, set(value) {
                    if (armed && Reflect.apply(hasOwn, this, ['valueMissing'])) {
                        armed = false;
                        hits++;
                        foreign.adoptNode(host);
                    }
                    define(this, 'valid', { value, writable: true, enumerable: true, configurable: true });
                }});
                armed = true;
                const found = host.querySelector(':valid');
                armed = false;
                return JSON.stringify([hits, found === input, host.ownerDocument === document]);
            } finally {
                if (descriptor) define(Object.prototype, 'valid', descriptor);
                else delete Object.prototype.valid;
            }
        })()",
        );
        assert_eq!(
            result, "[0,true,true]",
            "private selector classification must not call authored prototype setters"
        );
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn form_pseudo_valid_setter_matches_chrome158_control() {
    use sha2::{Digest, Sha256};
    let probe = include_str!("form_pseudo_valid_setter_probe.js");
    let collector = include_str!("form_pseudo_valid_setter_collector.mjs");
    let bytes = include_str!("form_pseudo_valid_setter_chrome158.json");
    assert_eq!(
        format!("{:x}", Sha256::digest(probe.as_bytes())),
        "a5a49aa8a683a7ab56b4051d0090f21737746a22dc32edad4a5673a532f88c19"
    );
    assert_eq!(
        format!("{:x}", Sha256::digest(collector.as_bytes())),
        "3b418cfd844719b2ade2a9124459200e892ce7016d587767adae4c092f3a30bc"
    );
    assert_eq!(
        format!("{:x}", Sha256::digest(bytes.as_bytes())),
        "6c1721d0aa85c3f7d45cd49ecf2705b734aa34ff2cabe4e3795c94f8272c238b"
    );
    let control: serde_json::Value = serde_json::from_str(bytes).unwrap();
    assert_eq!(control["channel"], "Stable");
    assert_eq!(control["platform"], "mac-arm64");
    assert_eq!(control["version"], "158.0.8127.88");
    assert_eq!(control["runtime"]["product"], "Chrome/158.0.8127.88");
    assert_eq!(control["runtime"]["jsVersion"], "15.8.62.31");
    assert_eq!(
        control["runtime"]["revision"],
        "@0cefb18236a23db1ebb6b2bc040fbbaf8cbe759e"
    );
    assert_eq!(
        control["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        control["probeSha256"],
        "a5a49aa8a683a7ab56b4051d0090f21737746a22dc32edad4a5673a532f88c19"
    );
    assert_eq!(
        control["collectorSha256"],
        "3b418cfd844719b2ade2a9124459200e892ce7016d587767adae4c092f3a30bc"
    );
    let expected = &control["result"];
    assert_eq!(expected.as_object().unwrap().len(), 4);
    for name in ["valid", "invalid", "ordinary", "positiveSetterControl"] {
        assert!(expected.get(name).is_some(), "missing Chrome case {name}");
    }
    let expression = format!("({probe})()");
    let actual = crate::browser_env::reference_target::probe_harness::run(&expression);
    let mut differences = Vec::new();
    crate::browser_env::reference_target::probe_harness::differences(
        "result",
        &actual,
        expected,
        &mut differences,
    );
    assert!(
        differences.is_empty(),
        "Chrome form pseudo setter differences:\n{}",
        differences.join("\n")
    );
}

#[test]
fn select_fragment_matches_seven_case_chrome158_control() {
    use sha2::{Digest, Sha256};
    let probe = include_str!("select_fragment_stable_probe.js");
    let collector = include_str!("select_fragment_stable_collector.mjs");
    let bytes = include_str!("select_fragment_chrome158.json");
    assert_eq!(
        format!("{:x}", Sha256::digest(probe.as_bytes())),
        "ecbd5e2e7c7a1a6299ff8288f79ce241e6ce9dcd6a1aaceb486184bfe9054881"
    );
    assert_eq!(
        format!("{:x}", Sha256::digest(collector.as_bytes())),
        "478bcc5d514707adf999cb3bfc04704b583b5e04b34588226c5f1093506499e4"
    );
    assert_eq!(
        format!("{:x}", Sha256::digest(bytes.as_bytes())),
        "722e3836699f4225577e186e51b82f85581643130d3646296e1fb4616cb291bf"
    );
    let control: serde_json::Value = serde_json::from_str(bytes).unwrap();
    assert_eq!(control["schema"], 1);
    assert_eq!(control["channel"], "Stable");
    assert_eq!(control["platform"], "mac-arm64");
    assert_eq!(control["version"], "158.0.8127.88");
    assert_eq!(control["runtime"]["product"], "Chrome/158.0.8127.88");
    assert_eq!(control["runtime"]["jsVersion"], "15.8.62.31");
    assert_eq!(
        control["runtime"]["revision"],
        "@0cefb18236a23db1ebb6b2bc040fbbaf8cbe759e"
    );
    assert_eq!(
        control["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        control["probeSha256"],
        "ecbd5e2e7c7a1a6299ff8288f79ce241e6ce9dcd6a1aaceb486184bfe9054881"
    );
    assert_eq!(
        control["collectorSha256"],
        "478bcc5d514707adf999cb3bfc04704b583b5e04b34588226c5f1093506499e4"
    );
    let expected = &control["result"];
    let rows = expected.as_array().unwrap();
    assert_eq!(rows.len(), 7);
    let names: Vec<_> = rows.iter().map(|row| row["id"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "select-input-option",
            "div-input-option",
            "select-input-option-text",
            "select-textarea-option",
            "select-option-input-option",
            "select-option-only",
            "select-nested-select"
        ]
    );
    let expression = format!("({})()", probe.trim().trim_end_matches(';'));
    let actual = crate::browser_env::reference_target::probe_harness::run(&expression);
    let mut differences = Vec::new();
    crate::browser_env::reference_target::probe_harness::differences(
        "result",
        &actual,
        expected,
        &mut differences,
    );
    assert!(
        differences.is_empty(),
        "Chrome select fragment differences:\n{}",
        differences.join("\n")
    );
}

#[test]
fn fast_call_retains_caught_termination_after_nested_host_cancellation() {
    struct ResetCheckpoints;
    impl Drop for ResetCheckpoints {
        fn drop(&mut self) {
            TERMINATE_AT.with(|at| at.set(None));
            TERMINATION_NESTED_CANCEL.with(|armed| armed.set(false));
            TERMINATION_STATE_AFTER_CANCEL.with(|state| state.set(None));
            TERMINATION_RECONCILED.with(|seen| seen.set(false));
        }
    }
    let _checkpoints = ResetCheckpoints;
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, "<body><main id=root><p>x</p></main>");
        assert_eq!(
            run(
                scope,
                r"globalThis.root=document.getElementById('root'); globalThis.call=x=>x.hasChildNodes(); %PrepareFunctionForOptimization(call); call(root); %OptimizeFunctionOnNextCall(call); String(call(root))"
            ),
            "true"
        );
        let before = FAST_HAS_CHILD_NODES_CALLS.load(std::sync::atomic::Ordering::Relaxed);
        TERMINATION_RECONCILED.with(|seen| seen.set(false));
        TERMINATION_STATE_AFTER_CANCEL.with(|state| state.set(None));
        TERMINATION_NESTED_CANCEL.with(|armed| armed.set(true));
        TERMINATE_AT.with(|at| at.set(Some(("method:flushed", Some(false)))));
        {
            v8::tc_scope!(let caught, scope);
            let source = v8::String::new(caught, "call(root)").unwrap();
            let result =
                v8::Script::compile(caught, source, None).and_then(|script| script.run(caught));
            assert!(result.is_none());
            assert!(caught.has_terminated());
            caught.cancel_terminate_execution();
            caught.reset();
        }
        assert!(FAST_HAS_CHILD_NODES_CALLS.load(std::sync::atomic::Ordering::Relaxed) > before);
        assert_eq!(
            TERMINATION_STATE_AFTER_CANCEL.with(|state| state.replace(None)),
            Some((true, false))
        );
        assert!(
            !TERMINATION_RECONCILED.with(|seen| seen.replace(false)),
            "ownership reconciliation ran after caught termination"
        );
        assert!(TERMINATE_AT.with(|at| at.replace(None)).is_none());
        assert!(!TERMINATION_NESTED_CANCEL.with(|armed| armed.replace(false)));
        assert_eq!(run(scope, "String(call(root))"), "true");
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn selector_shortcut_escaped_stateful_and_collection_conversion_contracts() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<body><input id=a required><input id=b>",
        );
        let before = SELECTOR_WORK.with(|work| work.coercion_helpers.get());
        let value = run(
            scope,
            r###"(() => {
          const a=document.getElementById('a'); a.className='a:b';
          const selectors=[String.raw`.a\:b:required`,String.raw`#\61:required`,String.raw`[class="a\:b"]:required`];
          const results=selectors.map(s=>[document.querySelector(s)?.id,a.matches(s),document.querySelectorAll(s).length]);
          let error; try { document.querySelectorAll({[Symbol.toPrimitive](){return {}}}); } catch(e) { error=e.message; }
          const fragment=document.createDocumentFragment(); const detached=document.createElement('div');
          for (const parent of [fragment,detached]) { const x=document.createElement('input'); x.className='a:b'; x.required=true; parent.appendChild(x); }
          const scope = [fragment,detached].map(parent=>parent.querySelectorAll(String.raw`:scope > .a\:b:required`).length);
          return JSON.stringify({results,error,scope});
        })()"###,
        );
        assert_eq!(
            value,
            r#"{"results":[["a",true,1],["a",true,1],["a",true,1]],"error":"Failed to execute 'querySelectorAll' on 'Document': Cannot convert object to primitive value","scope":[0,1]}"#
        );
        assert_eq!(
            SELECTOR_WORK.with(|work| work.coercion_helpers.get()),
            before,
            "primitive selectors and querySelectorAll retain their direct conversion paths"
        );
        assert_eq!(
            run(
                scope,
                "String(document.getElementById('a').matches({toString(){return 'input'}}))"
            ),
            "true"
        );
        assert_eq!(
            SELECTOR_WORK.with(|work| work.coercion_helpers.get()),
            before + 1,
            "matches object conversion exercises the helper budget positive control"
        );
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn computed_cascade_namespace_reads_stay_bounded() {
    tests::init_v8();
    let isolate = &mut tests::plain_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, "<body><main id=target>value</main>");
        run(
            scope,
            "globalThis.target=document.getElementById('target');getComputedStyle(target).color;'ready'",
        );
        PROFILE_NATIVE_ENTRIES.with(|entries| *entries.borrow_mut() = Some(HashMap::new()));
        let actual = run(
            scope,
            "(()=>{const seen=[];for(let i=0;i<16;i++){target.style.color=i%2?'red':'blue';seen.push(getComputedStyle(target).color);}return JSON.stringify(seen);})()",
        );
        let values: Vec<String> = serde_json::from_str(&actual).unwrap();
        for (index, value) in values.iter().enumerate() {
            assert_eq!(
                value,
                if index % 2 == 0 {
                    "rgb(0, 0, 255)"
                } else {
                    "rgb(255, 0, 0)"
                }
            );
        }
        let rows = take_native_entry_profile();
        let namespaces: usize = rows
            .iter()
            .filter(|(name, _)| name.ends_with(":namespaceURI"))
            .map(|(_, count)| count)
            .sum();
        eprintln!("namespace callbacks for 16 recomputations: {namespaces}");
        assert!(
            namespaces <= 176,
            "16 controlled recomputations must use at most 176 namespace callbacks (baseline: 208): {namespaces}; {rows:?}"
        );
        branch_coverage::save(scope);
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn computed_namespace_memo_preserves_svg_adoption_and_ignores_page_properties() {
    tests::init_v8();
    let isolate = &mut tests::plain_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<body><svg><rect id=rect fill=red></rect></svg>",
        );
        let actual = run(
            scope,
            r"(() => {
          const rect=document.getElementById('rect');
          Object.defineProperty(rect,'namespaceURI',{get(){throw Error('page namespace')}});
          Object.defineProperty(Object.prototype,'elementNamespace',{get(){throw Error('memo getter')},set(){throw Error('memo setter')},configurable:true});
          try {
            const first=getComputedStyle(rect).fill;
            const other=document.implementation.createHTMLDocument('');
            other.adoptNode(rect);other.body.append(rect);rect.setAttribute('fill','blue');
            return JSON.stringify([first,other.defaultView===null,getComputedStyle(rect).fill]);
          } finally { delete Object.prototype.elementNamespace; }
        })()",
        );
        assert_eq!(actual, r#"["rgb(255, 0, 0)",true,"rgb(0, 0, 255)"]"#);
        branch_coverage::save(scope);
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn optimized_has_attribute_uses_xml_owner_document_case() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, "<body></body>");
        let before = FAST_HAS_ATTRIBUTE_CALLS.load(std::sync::atomic::Ordering::Relaxed);
        assert_eq!(
            run(
                scope,
                r"(()=>{
          const d=document.implementation.createDocument('http://www.w3.org/1999/xhtml','div',null),x=d.documentElement;
          x.setAttributeNS(null,'NAME','upper');x.setAttributeNS(null,'name','lower');
          const call=(node,name)=>node.hasAttribute(name);%PrepareFunctionForOptimization(call);call(x,'NAME');%OptimizeFunctionOnNextCall(call);
          return String(call(x,'NAME') && call(x,'name') && !call(x,'Name'));
        })()"
            ),
            "true"
        );
        assert!(
            FAST_HAS_ATTRIBUTE_CALLS.load(std::sync::atomic::Ordering::Relaxed) > before,
            "XML control did not enter fast callback"
        );
        reset();
    }
    clear_interface_records(isolate);
}
