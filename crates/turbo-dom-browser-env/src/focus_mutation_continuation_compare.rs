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
        crate::browser_env::install_independent_html_checked(
            scope,
            "<!doctype html><html><body></body></html>",
        );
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
fn termination_case(focus_old: bool) {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_independent_html_checked(
            scope,
            "<!doctype html><html><body></body></html>",
        );
        let stop = v8::Function::new(scope, terminate_blur).unwrap();
        let key = v8::String::new(scope, "stopMutation").unwrap();
        context
            .global(scope)
            .create_data_property(scope, key.into(), stop.into());
        v8::tc_scope!(let catch, scope);
        let mutation = if focus_old {
            "old.tabIndex=0;old.addEventListener('blur',stopMutation);old.focus();right.replaceChildren(target);"
        } else {
            "target.addEventListener('blur',stopMutation);target.focus();right.replaceChildren(target);"
        };
        let source = format!(
            r#"
            globalThis.left=document.createElement('div');globalThis.right=document.createElement('div');
            globalThis.target=document.createElement('input');globalThis.old=document.createElement('b');
            document.body.append(left,right);left.append(target);right.append(old);
            globalThis.observer=new MutationObserver(()=>{{}});observer.observe(right,{{childList:true}});
            {mutation}
        "#
        );
        let source = v8::String::new(catch, &source).unwrap();
        let value = v8::Script::compile(catch, source, None).and_then(|script| script.run(catch));
        assert!(value.is_none());
        assert!(catch.has_terminated());
        catch.cancel_terminate_execution();
        catch.reset();
        let check = if focus_old {
            r#"(()=>{
                if(target.parentNode!==left||old.parentNode!==right||right.firstChild!==old||right.childNodes.length!==1)return false;
                if(observer.takeRecords().length!==0)return false;
                const recovery=document.createElement('i');right.appendChild(recovery);
                const rows=observer.takeRecords();return rows.length===1&&rows[0].addedNodes[0]===recovery&&old.nextSibling===recovery;
            })()"#
        } else {
            r#"(()=>{
                if(target.parentNode!==left||old.parentNode!==null||right.childNodes.length)throw new Error('terminated blur continued physical mutation '+JSON.stringify([target.parentNode===left,old.parentNode===null,right.childNodes.length,target.parentNode&&target.parentNode.nodeName,right.innerHTML]));
                observer.takeRecords();const recovery=document.createElement('i');right.appendChild(recovery);
                const rows=observer.takeRecords();return rows.length===1&&rows[0].addedNodes[0]===recovery;
            })()"#
        };
        let source = v8::String::new(catch, check).unwrap();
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
        termination_case(false);
        termination_case(true);
    }
}

// Host robustness: native consumers use the same insertion seam as outerText and
// document.open. Rejected input must leave both source and destination untouched.
fn host_insert_boundary(case: &str, expected_error: Option<&str>) {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_independent_html_checked(
            scope,
            "<!doctype html><html><body></body></html>",
        );
        let source = format!(
            r#"(()=>{{
            const parent=document.createElement('div'),source=document.createElement('div');
            const first=document.createElement('b'),second=document.createElement('i'),sentinel=document.createElement('u');
            document.body.append(parent,source);source.append(first,second);parent.append(sentinel);
            const fragment=document.createDocumentFragment();
            let receiver=parent,input=first,reference=null;
            const name={case:?};
            if(name==='text-parent')receiver=document.createTextNode('fixed');
            if(name==='foreign-reference')reference=second;
            if(name==='doctype')input=document.implementation.createDocumentType('html','','');
            if(name==='shadow-root')input=source.attachShadow({{mode:'open'}});
            if(name==='fragment'||name==='duplicate-fragment'){{fragment.append(first,second);input=fragment;reference=sentinel;}}
            globalThis.boundary={{parent,source,first,second,sentinel,fragment,receiver,input,reference}};
            return [receiver,input,reference];
            }})()"#
        );
        let code = v8::String::new(scope, &source).unwrap();
        let values = v8::Script::compile(scope, code, None)
            .and_then(|script| script.run(scope))
            .unwrap();
        let values = v8::Local::<v8::Array>::try_from(values).unwrap();
        let parent = values
            .get_index(scope, 0)
            .unwrap()
            .to_object(scope)
            .unwrap();
        let input = values
            .get_index(scope, 1)
            .unwrap()
            .to_object(scope)
            .unwrap();
        let reference = values.get_index(scope, 2).unwrap();
        let reference = if reference.is_null() {
            None
        } else {
            let reference = reference.to_object(scope).unwrap();
            Some(handle_of(scope, reference).unwrap())
        };
        let _owner = DomScope::for_object(scope, parent);
        let parent = handle_of(scope, parent).unwrap();
        let input_handle = handle_of(scope, input).unwrap();
        v8::tc_scope!(let catch, scope);
        let inserted = if case == "duplicate-fragment" {
            let inputs = [
                dom_mutations::Incoming::Node(input),
                dom_mutations::Incoming::Node(input),
            ];
            dom_mutations::insert_inputs(catch, parent, &inputs, reference, &[])
        } else {
            dom_mutations::insert(catch, parent, &[input_handle], reference, &[])
        };
        assert_eq!(inserted, expected_error.is_none(), "{case}");
        if let Some(expected_error) = expected_error {
            let error = catch.exception().unwrap().to_object(catch).unwrap();
            let key = v8::String::new(catch, "name").unwrap();
            let name = error.get(catch, key.into()).unwrap();
            assert_eq!(name.to_rust_string_lossy(catch), expected_error, "{case}");
            catch.reset();
        }
        let check = if expected_error.is_some() {
            r#"(()=>{const {parent,source,first,second,sentinel,input,receiver}=boundary;
            return parent.childNodes.length===1&&parent.firstChild===sentinel&&source.childNodes.length===2&&source.firstChild===first&&source.lastChild===second
                &&(receiver.nodeType!==3||receiver.data==='fixed')&&(input.nodeType!==10||input.parentNode===null);})()"#
        } else {
            r#"(()=>{const {parent,source,first,second,sentinel,fragment}=boundary;
            return source.childNodes.length===0&&fragment.childNodes.length===0&&parent.childNodes.length===3&&parent.firstChild===first&&first.nextSibling===second&&second.nextSibling===sentinel;})()"#
        };
        let code = v8::String::new(catch, check).unwrap();
        let value = v8::Script::compile(catch, code, None)
            .and_then(|script| script.run(catch))
            .unwrap();
        assert!(value.is_true(), "insertion atomicity: {case}");
        let code = v8::String::new(catch, "boundary.parent.appendChild(document.createElement('em'));boundary.parent.lastChild.localName==='em'").unwrap();
        let value = v8::Script::compile(catch, code, None)
            .and_then(|script| script.run(catch))
            .unwrap();
        assert!(value.is_true(), "post-error recovery: {case}");
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn focus_mutation_host_insertion_boundaries_preserve_atomicity() {
    for snapshot in [false, true] {
        let previous = SNAPSHOT_PATH_FOR_TEST.with(|value| value.replace(snapshot));
        let _restore = RestoreSnapshot(previous);
        for (case, error) in [
            ("text-parent", Some("HierarchyRequestError")),
            ("foreign-reference", Some("NotFoundError")),
            ("doctype", Some("HierarchyRequestError")),
            ("shadow-root", Some("HierarchyRequestError")),
            ("fragment", None),
            ("duplicate-fragment", None),
        ] {
            host_insert_boundary(case, error);
        }
    }
}

// The host consumer is deliberately reentrant. This is a native integration
// contract, separate from the public Chrome controls above.
fn host_replacement_consumer_case(move_old: bool) {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_independent_html_checked(
            scope,
            "<!doctype html><html><body></body></html>",
        );
        v8::tc_scope!(let scope, scope);
        let code = format!(
            r#"(()=>{{
            const moveOld={move_old};
            const left=document.createElement('div'),right=document.createElement('div'),third=document.createElement('div');
            const target=document.createElement('input'),old=document.createElement('input'),tail=document.createElement('b');
            document.body.append(left,right,third);left.append(target);right.append(old);
            if(moveOld)right.append(tail);
            const rows=[],observer=new MutationObserver(()=>{{}});observer.observe(right,{{childList:true}});
            let entered=false;
            if(moveOld){{target.addEventListener('blur',()=>target.setAttribute('data-phase','blur'));target.focus();}}
            else {{old.addEventListener('blur',()=>old.remove());old.focus();}}
            globalThis.runReplacementBoundary=()=>{{
                if(moveOld)right.replaceChild(target,old);else right.replaceChildren();
                const records=observer.takeRecords();
                const compound=records.filter(record=>record.addedNodes[0]===target);
                const valid=moveOld
                    ?entered&&old.parentNode===null&&third.childNodes.length===0&&right.firstChild===target&&target.nextSibling===tail&&compound.length===1&&compound[0].nextSibling===tail
                    :right.childNodes.length===0&&old.parentNode===null&&records.length===2&&records.every(record=>record.addedNodes.length===0&&record.removedNodes.length===1&&record.removedNodes[0]===old);
                const consumed=rows.filter(row=>row[0]==='right');
                const recovery=document.createElement('em');right.append(recovery);const after=observer.takeRecords();
                return valid&&consumed.length===(moveOld?2:1)&&after.length===1&&after[0].addedNodes[0]===recovery&&right.lastChild===recovery;
            }};
            return event=>{{
                if(moveOld&&!entered&&event.target===target&&event.type==='attributes'){{entered=true;third.appendChild(old);}}
                if(event.target===right)rows.push(['right',event.addedNodes.length,event.removedNodes.length]);
            }};
            }})()"#
        );
        let code = v8::String::new(scope, &code).unwrap();
        let callback = v8::Script::compile(scope, code, None)
            .and_then(|script| script.run(scope))
            .unwrap();
        let callback = v8::Local::<v8::Function>::try_from(callback).unwrap();
        let _owner = DomScope::enter(context.get_slot::<DomContextId>().unwrap().0);
        let document = wrap(scope, with_tree(Tree::root).unwrap());
        assert!(install_mutation_consumer(scope, document, callback));
        let code = v8::String::new(scope, "runReplacementBoundary()").unwrap();
        let value = v8::Script::compile(scope, code, None).and_then(|script| script.run(scope));
        assert!(
            value.is_some_and(|value| value.is_true()),
            "host replacement boundary move_old={move_old}: {:?}",
            scope
                .exception()
                .map(|value| value.to_rust_string_lossy(scope))
        );
        remove_mutation_consumer(scope, document);
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn focus_mutation_host_replacement_reentry_preserves_records_and_recovers() {
    for snapshot in [false, true] {
        let previous = SNAPSHOT_PATH_FOR_TEST.with(|value| value.replace(snapshot));
        let _restore = RestoreSnapshot(previous);
        host_replacement_consumer_case(false);
        host_replacement_consumer_case(true);
    }
}

const COVERAGE_BOUNDARY_CONTROLS: &[Control] = &[Control {
    probe: include_str!("../tests/oracles/focus-mutation-coverage-boundaries/probe.js"),
    cases: include_str!("../tests/oracles/focus-mutation-coverage-boundaries/cases.json"),
    collector: include_str!("../tests/oracles/focus-mutation-coverage-boundaries/collect.mjs"),
    sources: include_str!("../tests/oracles/focus-mutation-coverage-boundaries/source-sha256.json"),
    receipt: include_str!(
        "../tests/oracles/focus-mutation-coverage-boundaries/chrome-stable-formatted.json"
    ),
    receipt_hash: "d3fd6693ce4573294f9c9b272a7aff616528344d731988869f7df54b8ac2a269",
    count: 7,
}];

#[test]
fn focus_mutation_fragment_and_removal_boundaries_match_chrome() {
    compare_controls(COVERAGE_BOUNDARY_CONTROLS);
}

#[test]
fn focus_mutation_fragment_and_removal_boundaries_match_chrome_snapshot() {
    tests::init_v8();
    snapshot_blob().unwrap();
    let previous = SNAPSHOT_PATH_FOR_TEST.with(|value| value.replace(true));
    let _restore = RestoreSnapshot(previous);
    compare_controls(COVERAGE_BOUNDARY_CONTROLS);
}

const REMOVAL_SNAPSHOT_CONTROLS: &[Control] = &[Control {
    probe: include_str!("../tests/oracles/focus-removal-semantic-snapshot/probe.js"),
    cases: include_str!("../tests/oracles/focus-removal-semantic-snapshot/cases.json"),
    collector: include_str!("../tests/oracles/focus-removal-semantic-snapshot/collect.mjs"),
    sources: include_str!("../tests/oracles/focus-removal-semantic-snapshot/source-sha256.json"),
    receipt: include_str!(
        "../tests/oracles/focus-removal-semantic-snapshot/chrome-stable-formatted.json"
    ),
    receipt_hash: "b129f1cffdbe76cabf5fd97a2fddbf99ee8e971e8d1135316d876afec6921cdc",
    count: 5,
}];

#[test]
fn focus_mutation_removed_snapshot_inverses_match_chrome() {
    compare_controls(REMOVAL_SNAPSHOT_CONTROLS);
}

#[test]
fn focus_mutation_removed_snapshot_inverses_match_chrome_snapshot() {
    let previous = SNAPSHOT_PATH_FOR_TEST.with(|value| value.replace(true));
    let _restore = RestoreSnapshot(previous);
    compare_controls(REMOVAL_SNAPSHOT_CONTROLS);
}

const REMOVE_ALL_ONCE_CONTROLS: &[Control] = &[Control {
    probe: include_str!("../tests/oracles/focus-remove-all-once/probe.js"),
    cases: include_str!("../tests/oracles/focus-remove-all-once/cases.json"),
    collector: include_str!("../tests/oracles/focus-remove-all-once/collect.mjs"),
    sources: include_str!("../tests/oracles/focus-remove-all-once/source-sha256.json"),
    receipt: include_str!("../tests/oracles/focus-remove-all-once/chrome-stable-formatted.json"),
    receipt_hash: "98a5867fa869ed1581702bffadd95c2809595b786f58f6b10343f5a32ad706eb",
    count: 2,
}];

#[test]
fn focus_mutation_remove_all_focus_once_matches_chrome() {
    compare_controls(REMOVE_ALL_ONCE_CONTROLS);
}

#[test]
fn focus_mutation_remove_all_focus_once_matches_chrome_snapshot() {
    let previous = SNAPSHOT_PATH_FOR_TEST.with(|value| value.replace(true));
    let _restore = RestoreSnapshot(previous);
    compare_controls(REMOVE_ALL_ONCE_CONTROLS);
}

// Embedder robustness: the native insertion seam must revalidate wrapper owners
// after adoptedCallback runs. This is not a public Chrome parity receipt.
fn host_adoption_boundary_case(move_destination: bool, reference: bool) {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_independent_html_checked(
            scope,
            "<!doctype html><html><body></body></html>",
        );
        let code = format!(
            r#"(()=>{{
            const moveDestination={move_destination};
            const foreign=document.implementation.createHTMLDocument('source');
            const third=document.implementation.createHTMLDocument('third');
            const parent=document.createElement('div'),old=document.createElement('b');
            document.body.append(parent);parent.append(old);
            let adopted=0;
            customElements.define('x-boundary-adoption',class extends HTMLElement {{
                adoptedCallback() {{
                    adopted++;
                    if(adopted===2)third.body.append(third.adoptNode(moveDestination?parent:old));
                }}
            }});
            const input=document.createElement('x-boundary-adoption');
            foreign.body.append(foreign.adoptNode(input));
            const observer=new MutationObserver(()=>{{}});observer.observe(parent,{{childList:true}});
            globalThis.adoptionBoundary={{parent,old,input,foreign,third,observer,get adopted(){{return adopted;}}}};
            return [parent,input,old];
        }})()"#
        );
        let code = v8::String::new(scope, &code).unwrap();
        let values = v8::Script::compile(scope, code, None)
            .unwrap()
            .run(scope)
            .unwrap();
        let values = v8::Local::<v8::Array>::try_from(values).unwrap();
        let parent = values
            .get_index(scope, 0)
            .unwrap()
            .to_object(scope)
            .unwrap();
        let input = values
            .get_index(scope, 1)
            .unwrap()
            .to_object(scope)
            .unwrap();
        let old = values
            .get_index(scope, 2)
            .unwrap()
            .to_object(scope)
            .unwrap();
        let _owner = DomScope::for_object(scope, parent);
        let parent_handle = handle_of(scope, parent).unwrap();
        let old_handle = handle_of(scope, old).unwrap();
        v8::tc_scope!(let catch, scope);
        let remove = if reference {
            Vec::new()
        } else {
            vec![old_handle]
        };
        let success = dom_mutations::insert_inputs(
            catch,
            parent_handle,
            &[dom_mutations::Incoming::Node(input)],
            reference.then_some(old_handle),
            &remove,
        );
        assert!(!success, "changed owner must reject retained replacement");
        let error = catch.exception().unwrap().to_object(catch).unwrap();
        let key = v8::String::new(catch, "name").unwrap();
        let name = error.get(catch, key.into()).unwrap();
        assert_eq!(name.to_rust_string_lossy(catch), "NotFoundError");
        catch.reset();

        let check = format!(
            r#"(()=>{{
            const {{parent,old,input,third,observer,adopted}}=adoptionBoundary;
            const moveDestination={move_destination};
            if(adopted!==2||input.parentNode!==null||input.ownerDocument!==document)return false;
            if(moveDestination){{if(parent.ownerDocument!==third||old.parentNode!==parent||old.ownerDocument!==third)return false;}}
            else if(parent.ownerDocument!==document||old.parentNode!==third.body||old.ownerDocument!==third||parent.childNodes.length!==0)return false;
            const before=observer.takeRecords();
            if(before.length!==(moveDestination?0:1))return false;
            if(before.length&&before[0].removedNodes[0]!==old)return false;
            const recovery=parent.ownerDocument.createElement('em');parent.append(recovery);
            const after=observer.takeRecords();
            return after.length===1&&after[0].addedNodes[0]===recovery&&parent.lastChild===recovery;
        }})()"#
        );
        let code = v8::String::new(catch, &check).unwrap();
        let value = v8::Script::compile(catch, code, None).and_then(|script| script.run(catch));
        assert!(
            value.is_some_and(|value| value.is_true()),
            "owner-boundary recovery: {:?}",
            catch
                .exception()
                .map(|value| value.to_rust_string_lossy(catch))
        );
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn focus_mutation_host_adoption_revalidates_retained_replacements() {
    for snapshot in [false, true] {
        let previous = SNAPSHOT_PATH_FOR_TEST.with(|value| value.replace(snapshot));
        let _restore = RestoreSnapshot(previous);
        host_adoption_boundary_case(false, false);
        host_adoption_boundary_case(true, false);
        host_adoption_boundary_case(false, true);
    }
}

// A host watchdog may interrupt either notification phase. Cancelling it must
// leave the next mutation deliverable without retaining an active batch scope.
fn host_delivery_termination_case(slot: bool) {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_independent_html_checked(
            scope,
            "<!doctype html><html><body></body></html>",
        );
        let stop = v8::Function::new(scope, terminate_blur).unwrap();
        let key = v8::String::new(scope, "stopDelivery").unwrap();
        context
            .global(scope)
            .create_data_property(scope, key.into(), stop.into());
        let source = format!(
            r#"(()=>{{
            const slotPhase={slot};
            const host=document.createElement('div');document.body.append(host);
            const root=host.attachShadow({{mode:'open'}});const slot=document.createElement('slot');root.append(slot);
            const trace=[];let interrupted=false;
            const stop=()=>{{trace.push('first');if(!interrupted){{interrupted=true;stopDelivery();}}}};
            if(slotPhase){{slot.addEventListener('slotchange',stop);slot.addEventListener('slotchange',()=>trace.push('second'));}}
            else {{new MutationObserver(stop).observe(host,{{childList:true}});new MutationObserver(()=>trace.push('second')).observe(host,{{childList:true}});}}
            globalThis.deliveryBoundary={{host,trace}};
            host.append(document.createElement('b'));
            return true;
        }})()"#
        );
        let source = v8::String::new(scope, &source).unwrap();
        assert!(v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap()
            .is_true());
        v8::tc_scope!(let catch, scope);
        catch.perform_microtask_checkpoint();
        assert!(catch.has_terminated() || catch.is_execution_terminating());
        catch.cancel_terminate_execution();
        catch.reset();
        let source = v8::String::new(catch, "JSON.stringify(deliveryBoundary.trace)").unwrap();
        let value = v8::Script::compile(catch, source, None)
            .unwrap()
            .run(catch)
            .unwrap();
        assert_eq!(value.to_rust_string_lossy(catch), r#"["first"]"#);
        let source=v8::String::new(catch,"deliveryBoundary.trace.length=0;deliveryBoundary.host.append(document.createElement('i'));true").unwrap();
        assert!(v8::Script::compile(catch, source, None)
            .unwrap()
            .run(catch)
            .unwrap()
            .is_true());
        catch.perform_microtask_checkpoint();
        let source = v8::String::new(catch, "JSON.stringify(deliveryBoundary.trace)").unwrap();
        let value = v8::Script::compile(catch, source, None)
            .unwrap()
            .run(catch)
            .unwrap();
        assert_eq!(value.to_rust_string_lossy(catch), r#"["first","second"]"#);
        reset();
    }
    clear_interface_records(isolate);
}

#[test]
fn focus_mutation_host_notification_termination_recovers_each_delivery_phase() {
    for snapshot in [false, true] {
        let previous = SNAPSHOT_PATH_FOR_TEST.with(|value| value.replace(snapshot));
        let _restore = RestoreSnapshot(previous);
        host_delivery_termination_case(false);
        host_delivery_termination_case(true);
    }
}

fn direct_removal_termination_case(operation: &str) {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_independent_html_checked(
            scope,
            "<!doctype html><html><body></body></html>",
        );
        isolate_direct_removal_termination(scope, context, operation);
        reset();
    }
    clear_interface_records(isolate);
}

fn isolate_direct_removal_termination(
    scope: &mut v8::PinScope,
    context: v8::Local<v8::Context>,
    operation: &str,
) {
    let stop = v8::Function::new(scope, terminate_blur).unwrap();
    let key = v8::String::new(scope, "stopMutation").unwrap();
    context
        .global(scope)
        .create_data_property(scope, key.into(), stop.into());
    v8::tc_scope!(let catch, scope);
    let source = format!(
        r#"
        globalThis.destination=document.createElement('div');
        globalThis.target=document.createElement('input');
        document.body.append(destination);destination.append(target);
        globalThis.observer=new MutationObserver(()=>{{}});observer.observe(destination,{{childList:true}});
        target.addEventListener('blur',stopMutation);target.focus();
        {operation};
    "#
    );
    let source = v8::String::new(catch, &source).unwrap();
    let result = v8::Script::compile(catch, source, None).and_then(|script| script.run(catch));
    assert!(
        result.is_none(),
        "{operation}: watchdog must interrupt caller"
    );
    assert!(
        catch.has_terminated(),
        "{operation}: original termination retained"
    );
    catch.cancel_terminate_execution();
    catch.reset();
    let state = v8::String::new(catch, "JSON.stringify([target.parentNode===destination,destination.firstChild===target,destination.childNodes.length,observer.takeRecords().length])").unwrap();
    let state = v8::Script::compile(catch, state, None)
        .unwrap()
        .run(catch)
        .unwrap();
    assert_eq!(
        state.to_rust_string_lossy(catch),
        "[true,true,1,0]",
        "{operation}: physical children and observer records after interruption"
    );
    let check = v8::String::new(
        catch,
        r#"(()=>{
        target.removeEventListener('blur',stopMutation);
        target.focus();target.remove();
        const rows=observer.takeRecords();
        return target.parentNode===null&&rows.length===1&&rows[0].removedNodes[0]===target;
    })()"#,
    )
    .unwrap();
    let result = v8::Script::compile(catch, check, None).and_then(|script| script.run(catch));
    assert!(
        result.is_some_and(|value| value.is_true()),
        "{operation}: interrupted removal must preserve physical children and recover"
    );
}

fn direct_removal_termination_modes(operation: &str) {
    for snapshot in [false, true] {
        let previous = SNAPSHOT_PATH_FOR_TEST.with(|value| value.replace(snapshot));
        let _restore = RestoreSnapshot(previous);
        direct_removal_termination_case(operation);
    }
}

#[test]
fn focus_direct_remove_child_termination_preserves_children_and_recovers() {
    direct_removal_termination_modes("destination.removeChild(target)");
}
#[test]
fn focus_direct_remove_self_termination_preserves_children_and_recovers() {
    direct_removal_termination_modes("target.remove()");
}
#[test]
fn focus_direct_inner_html_termination_preserves_children_and_recovers() {
    direct_removal_termination_modes("destination.innerHTML='<i></i>'");
}
#[test]
fn focus_direct_text_content_termination_preserves_children_and_recovers() {
    direct_removal_termination_modes("destination.textContent='replacement'");
}
