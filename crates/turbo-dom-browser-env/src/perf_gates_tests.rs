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
        install_with_html(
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

#[test]
fn optimized_has_child_nodes_uses_fast_api_and_preserves_brand_error() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_with_html(scope, "<body><main id=root><p>x</p></main>");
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
        install_with_html(scope, "<body><main id=new></main>");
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
        install_with_html(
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
                vector.setAttribute('data-X', 'yes');
                const call = globalThis.attributeCall = (node, name) => node.hasAttribute(name);
                %PrepareFunctionForOptimization(call);
                if (!call(root, 'data-x')) throw new Error('slow result');
                %OptimizeFunctionOnNextCall(call);
                if (!call(root, 'data-x')) throw new Error('fast result');
                const checks = [
                  call(root, 'DATA-X'), call(root, 'é'),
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
        reset();
        install_with_html(scope, "<body><main id=new></main>");
        assert_eq!(
            run(scope, "try { attributeCall(oldAttributeRoot, 'data-x'); 'missed'; } catch (e) { e.name + ': ' + e.message; }"),
            "TypeError: Illegal invocation"
        );
        reset();
    }
    clear_interface_records(isolate);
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
        install_with_html(scope, "<body><main id=root><p>x</p></main>");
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
        install_with_html(scope, "<body><main id=root data-x=1></main>");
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
        install_with_html(scope, "<body><main id=root data-x=1><p>x</p></main>");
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
        install_with_html(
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
fn memoized_invalid_selectors_still_throw_chromes_exact_syntax_error() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_with_html(scope, "<body><div id=a></div>");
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
        install_with_html(scope, "<body><div id=a class=x></div>");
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
        install_with_html(scope, "<body><p class=memo-a></p>");
        let units: Vec<u16> = "p.memo-a".encode_utf16().collect();
        assert_eq!(
            run(
                scope,
                "String(document.querySelectorAll('p.memo-a').length)"
            ),
            "1"
        );
        assert!(selector_memo_contains(&units));
        install_with_html(scope, "<body><p class=memo-a></p><p class=memo-a></p>");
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
        install_with_html(scope, "<body><p>x</p>");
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
        install_with_html(scope, "<body><p>y</p>");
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
        install_with_html(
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
        install_with_html(scope, "<body><div id=root></div>");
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
        install_with_html(scope, "<body><form id=f></form>");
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
        install_with_html(scope, "<body><label for=a>A</label><input id=a>");
        assert_eq!(
            run(scope, "String(document.getElementById('a').labels.length)"),
            "1"
        );
        install_with_html(scope, "<body><input id=a><label>B<input id=b></label>");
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
        install_with_html(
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
        install_with_html(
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
        install_with_html(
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
        install_with_html(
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
        install_with_html(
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
        install_with_html(scope, "<body><div id=a><b>x</b></div>");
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
        install_with_html(scope, "<body><div id=a><b>x</b><i>y</i></div>");
        run(scope, "globalThis.a = document.getElementById('a'); 'ok'");
        let before = RAW_VIEWS_BUILT.with(std::cell::Cell::get);
        let out = run(
            scope,
            "let n = 0; for (let i = 0; i < 1000; i++) { n += a.parentNode === document.body ? 1 : 0; \
             n += a.firstChild.nextSibling.nodeName === 'I' ? 1 : 0; a.firstChild.textContent = 'x' + (i % 3); } \
             String(n) + ':' + a.textContent",
        );
        assert_eq!(out, "2000:x0y");
        let built = RAW_VIEWS_BUILT.with(std::cell::Cell::get) - before;
        assert!(
            built <= 8,
            "{built} raw views built for ~16000 projected accessor calls"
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
        install_with_html(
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
        install_with_html(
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
        install_with_html(scope, &html);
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
        install_with_html(scope, "<!doctype html><title>head</title><body>");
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
