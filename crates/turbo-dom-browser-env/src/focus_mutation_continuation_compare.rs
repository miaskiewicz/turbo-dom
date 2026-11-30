//! Public reentrant mutation continuations and compound records, recorded in Stable Chrome.
use super::*;
use sha2::{Digest, Sha256};

struct Control {
    probe: &'static str,
    cases: &'static str,
    collector: &'static str,
    sources: &'static str,
    receipt: &'static str,
    receipt_hash: &'static str,
    count: usize,
}

const CONTROLS: &[Control] = &[
    Control {
        probe: include_str!("../tests/oracles/focus-mutation-continuation-33/probe.js"),
        cases: include_str!("../tests/oracles/focus-mutation-continuation-33/cases.json"),
        collector: include_str!("../tests/oracles/focus-mutation-continuation-33/collect.mjs"),
        sources: include_str!("../tests/oracles/focus-mutation-continuation-33/source-sha256.json"),
        receipt: include_str!(
            "../tests/oracles/focus-mutation-continuation-33/chrome-stable-formatted.json"
        ),
        receipt_hash: "65a3b7dfb8e0b32df81326bfc8ba9e80c4acbd4c99fe42e2abc4d4efddcc2fab",
        count: 33,
    },
    Control {
        probe: include_str!("../tests/oracles/focus-mutation-continuation-36/probe.js"),
        cases: include_str!("../tests/oracles/focus-mutation-continuation-36/cases.json"),
        collector: include_str!("../tests/oracles/focus-mutation-continuation-36/collect.mjs"),
        sources: include_str!("../tests/oracles/focus-mutation-continuation-36/source-sha256.json"),
        receipt: include_str!(
            "../tests/oracles/focus-mutation-continuation-36/chrome-stable-formatted.json"
        ),
        receipt_hash: "3ef32a047a567e1cef47a615150e8b4c06fdc8099c12c4638320bed56ef2e5b2",
        count: 36,
    },
    Control {
        probe: include_str!("../tests/oracles/focus-mutation-continuation-observers/probe.js"),
        cases: include_str!("../tests/oracles/focus-mutation-continuation-observers/cases.json"),
        collector: include_str!(
            "../tests/oracles/focus-mutation-continuation-observers/collect.mjs"
        ),
        sources: include_str!(
            "../tests/oracles/focus-mutation-continuation-observers/source-sha256.json"
        ),
        receipt: include_str!(
            "../tests/oracles/focus-mutation-continuation-observers/chrome-stable-formatted.json"
        ),
        receipt_hash: "e900da11476513c8eebaaafb11a9b443232f33fd43bc0e9b527194616fb5451c",
        count: 86,
    },
];

fn compare_controls(controls: &[Control]) {
    let mut differences = Vec::new();
    for control in controls {
        let sources: serde_json::Value = serde_json::from_str(control.sources).unwrap();
        for (name, bytes) in [
            ("probe.js", control.probe),
            ("cases.json", control.cases),
            ("collect.mjs", control.collector),
        ] {
            assert_eq!(
                sources[name],
                format!("{:x}", Sha256::digest(bytes.as_bytes()))
            );
        }
        assert_eq!(
            format!("{:x}", Sha256::digest(control.receipt.as_bytes())),
            control.receipt_hash
        );
        let receipt: serde_json::Value = serde_json::from_str(control.receipt).unwrap();
        assert_eq!(receipt["sources"], sources);
        assert_eq!(receipt["channel"], "Stable");
        assert_eq!(receipt["browser"], "158.0.8127.88");
        assert_eq!(receipt["v8"], "15.8.62.31");
        assert_eq!(
            receipt["executableSha256"],
            "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
        );
        let names: Vec<String> = serde_json::from_str(control.cases).unwrap();
        assert_eq!(names.len(), control.count);
        assert_eq!(
            receipt["result"]["cases"].as_object().unwrap().len(),
            control.count
        );
        for name in names {
            let actual = reference_target::probe_harness::run(&format!(
                "({})({})",
                control.probe,
                serde_json::to_string(&name).unwrap()
            ));
            reference_target::probe_harness::differences(
                &name,
                &actual,
                &receipt["result"]["cases"][&name],
                &mut differences,
            );
        }
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}

#[test]
fn focus_reentrant_mutation_matches_chrome() {
    compare_controls(CONTROLS);
}

struct RestoreSnapshot(bool);
impl Drop for RestoreSnapshot {
    fn drop(&mut self) {
        SNAPSHOT_PATH_FOR_TEST.with(|value| value.set(self.0));
    }
}

#[test]
fn focus_reentrant_mutation_matches_chrome_snapshot() {
    tests::init_v8();
    snapshot_blob().unwrap();
    let previous = SNAPSHOT_PATH_FOR_TEST.with(|value| value.replace(true));
    let _restore = RestoreSnapshot(previous);
    compare_controls(CONTROLS);
}

const REVIEW_CONTROLS: &[Control] = &[Control {
    probe: include_str!("../tests/oracles/focus-mutation-continuation-review/probe.js"),
    cases: include_str!("../tests/oracles/focus-mutation-continuation-review/cases.json"),
    collector: include_str!("../tests/oracles/focus-mutation-continuation-review/collect.mjs"),
    sources: include_str!("../tests/oracles/focus-mutation-continuation-review/source-sha256.json"),
    receipt: include_str!(
        "../tests/oracles/focus-mutation-continuation-review/chrome-stable-formatted.json"
    ),
    receipt_hash: "97ab410b1dc04e878d1a0ef6f9acb9292814f17692da7375a297294f48903d14",
    count: 2,
}];

#[test]
fn focus_mutation_review_observer_interest_and_transients() {
    compare_controls(REVIEW_CONTROLS);
}
#[test]
fn focus_mutation_review_observer_interest_and_transients_snapshot() {
    tests::init_v8();
    snapshot_blob().unwrap();
    let previous = SNAPSHOT_PATH_FOR_TEST.with(|value| value.replace(true));
    let _restore = RestoreSnapshot(previous);
    compare_controls(REVIEW_CONTROLS);
}

fn consumer_case(failure: bool) {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_independent_html(scope, "<!doctype html><html><body></body></html>");
        v8::tc_scope!(let scope, scope);
        let source = format!(
            r#"(()=>{{
            const failure={failure};
            const left=document.createElement('div'),right=document.createElement('div'),target=document.createElement('input'),old=document.createElement('b'),extra=document.createElement('i');
            document.body.append(left,right);left.append(target);right.append(old);
            const script=document.createElement('script');target.appendChild(script);
            const names=new Map([[left,'left'],[right,'right'],[target,'target'],[old,'old'],[extra,'extra'],[script,'script']]);
            const labels=nodes=>[...nodes].map(node=>names.get(node)||node.nodeName);
            const observer=new MutationObserver(()=>{{}});observer.observe(left,{{childList:true}});observer.observe(right,{{childList:true}});
            let phase='before';const rows=[];let candidates;
            target.addEventListener('blur',()=>{{
                phase='blur';
                if(failure)target.appendChild(right);else right.appendChild(extra);
                phase='blur-ended';
            }});
            target.focus();
            globalThis.runConsumerCase=()=>{{
                let error;try{{right.replaceChildren(target);}}catch(caught){{error={{name:caught.name,message:caught.message}};}}
                return JSON.stringify({{rows,error,candidates,source:target.parentNode===left,destination:labels(right.childNodes),oldDetached:old.parentNode===null}});
            }};
            return event=>{{
                if(!names.has(event.target))return;
                if(event.target===right&&event.addedNodes[0]===target)candidates=labels(event.scriptCandidates);
                rows.push([event.type,names.get(event.target),labels(event.addedNodes),labels(event.removedNodes),phase]);
                if(event.target===right&&event.addedNodes[0]===extra)extra.setAttribute('data-consumer','nested');
                if(failure&&event.target===right&&event.removedNodes[0]===old)throw new Error('host consumer sentinel');
            }};
        }})()"#
        );
        let source = v8::String::new(scope, &source).unwrap();
        let callback = v8::Script::compile(scope, source, None)
            .and_then(|script| script.run(scope))
            .unwrap();
        let callback = v8::Local::<v8::Function>::try_from(callback).unwrap();
        let _owner = DomScope::enter(context.get_slot::<DomContextId>().unwrap().0);
        let document = wrap(scope, with_tree(Tree::root).unwrap());
        assert!(install_mutation_consumer(scope, document, callback));
        let source = v8::String::new(scope, "runConsumerCase()").unwrap();
        let result = v8::Script::compile(scope, source, None).and_then(|script| script.run(scope));
        assert!(
            result.is_some(),
            "{:?}",
            scope
                .exception()
                .map(|value| value.to_rust_string_lossy(scope))
        );
        let actual: serde_json::Value =
            serde_json::from_str(&result.unwrap().to_rust_string_lossy(scope)).unwrap();
        if failure {
            assert_eq!(actual["error"]["name"], "HierarchyRequestError");
            assert_eq!(actual["error"]["message"], "Failed to execute 'replaceChildren' on 'Element': The new child element contains the parent.");
            assert_eq!(actual["destination"], serde_json::json!([]));
            assert_eq!(
                actual["rows"],
                serde_json::json!([
                    ["childList", "target", ["right"], [], "blur"],
                    ["childList", "left", [], ["target"], "blur-ended"],
                    ["childList", "right", [], ["old"], "blur-ended"]
                ])
            );
        } else {
            assert!(actual.get("error").is_none());
            assert_eq!(actual["candidates"], serde_json::json!(["script"]));
            assert_eq!(
                actual["destination"],
                serde_json::json!(["extra", "target"])
            );
            assert_eq!(
                actual["rows"],
                serde_json::json!([
                    ["childList", "right", ["extra"], [], "blur"],
                    ["attributes", "extra", [], [], "blur"],
                    ["childList", "left", [], ["target"], "blur-ended"],
                    ["childList", "right", ["target"], ["old"], "blur-ended"]
                ])
            );
        }
        assert_eq!(actual["oldDetached"], true);
        remove_mutation_consumer(scope, document);
        reset();
    }
    clear_interface_records(isolate);
}
#[test]
fn focus_mutation_consumer_preserves_original_compounds_and_late_errors() {
    for snapshot in [false, true] {
        let previous = SNAPSHOT_PATH_FOR_TEST.with(|value| value.replace(snapshot));
        let _restore = RestoreSnapshot(previous);
        consumer_case(false);
        consumer_case(true);
    }
}

fn terminate_blur(scope: &mut v8::PinScope, _: v8::FunctionCallbackArguments, _: v8::ReturnValue) {
    scope.terminate_execution();
}
fn termination_case() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_independent_html(scope, "<!doctype html><html><body></body></html>");
        let stop = v8::Function::new(scope, terminate_blur).unwrap();
        let key = v8::String::new(scope, "stopMutation").unwrap();
        context
            .global(scope)
            .create_data_property(scope, key.into(), stop.into());
        v8::tc_scope!(let catch, scope);
        let source = v8::String::new(catch,r#"
            globalThis.left=document.createElement('div');globalThis.right=document.createElement('div');
            globalThis.target=document.createElement('input');globalThis.old=document.createElement('b');
            document.body.append(left,right);left.append(target);right.append(old);
            globalThis.observer=new MutationObserver(()=>{});observer.observe(right,{childList:true});
            target.addEventListener('blur',stopMutation);target.focus();right.replaceChildren(target);
        "#).unwrap();
        let value = v8::Script::compile(catch, source, None).and_then(|script| script.run(catch));
        assert!(value.is_none());
        assert!(catch.has_terminated());
        catch.cancel_terminate_execution();
        catch.reset();
        let source=v8::String::new(catch,r#"(()=>{
            if(target.parentNode!==left||old.parentNode!==null||right.childNodes.length)throw new Error('terminated blur continued physical mutation '+JSON.stringify([target.parentNode===left,old.parentNode===null,right.childNodes.length,target.parentNode&&target.parentNode.nodeName,right.innerHTML]));
            observer.takeRecords();const recovery=document.createElement('i');right.appendChild(recovery);
            const rows=observer.takeRecords();return rows.length===1&&rows[0].addedNodes[0]===recovery;
        })()"#).unwrap();
        let value = v8::Script::compile(catch, source, None).and_then(|script| script.run(catch));
        assert!(
            value.is_some_and(|value| value.is_true()),
            "{:?}",
            catch
                .exception()
                .map(|value| value.to_rust_string_lossy(catch))
        );
        reset();
    }
    clear_interface_records(isolate);
}
#[test]
fn focus_mutation_termination_does_not_continue_detachment_or_leave_scope() {
    for snapshot in [false, true] {
        let previous = SNAPSHOT_PATH_FOR_TEST.with(|value| value.replace(snapshot));
        let _restore = RestoreSnapshot(previous);
        termination_case();
    }
}
