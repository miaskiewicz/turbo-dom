//! Real fast/slow entry and Chrome controls for token reads.
use super::*;
fn run(scope: &mut v8::PinScope, code: &str) -> String {
    v8::tc_scope!(let scope,scope);
    let source = v8::String::new(scope, code).unwrap();
    v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", scope.exception().unwrap().to_rust_string_lossy(scope)))
        .to_rust_string_lossy(scope)
}
#[test]
fn token_contains_matches_chrome_conversion_and_brand_controls() {
    tests::init_v8();
    let isolate = &mut tests::plain_isolate();
    v8::scope!(let scope,isolate);
    for mode in [DomConformance::Chrome158, DomConformance::Spec] {
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        set_dom_conformance(scope, mode);
        install_independent_html_checked(scope, "<!doctype html><body>");
        install_chrome158_surface(scope);
        let actual: serde_json::Value =
            serde_json::from_str(&run(scope, include_str!("token_contains_0812_probe.js")))
                .unwrap();
        let expected: serde_json::Value = serde_json::from_str(include_str!(
            "../../../harness/dom-wpt/oracles/token-contains-0812-chrome158.json"
        ))
        .unwrap();
        assert_eq!(actual, expected["results"][0]["result"], "{mode:?}");
        branch_coverage::save(scope);
    }
}

#[test]
fn token_contains_enters_fast_overload_and_preserves_slow_conversion() {
    use std::sync::atomic::Ordering::Relaxed;
    tests::init_v8();
    let isolate = &mut tests::plain_isolate();
    v8::scope!(let scope,isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    // The current-document installer keeps the ambient owner scope active.
    // Parser-built attributes leave no queued DOM mutation to flush.
    install_with_html_checked(
        scope,
        "<!doctype html><body><div id=tokens class='one é 漢'></div>",
    );
    let before = token_contains::FAST_CALLS.load(Relaxed);
    assert_eq!(
        run(
            scope,
            r#"(()=>{
        globalThis.tokensOwner=document.getElementById('tokens');
        globalThis.tokensList=tokensOwner.classList;
        globalThis.containsCall=(list,token)=>list.contains(token);
        %PrepareFunctionForOptimization(containsCall);
        containsCall(tokensList,'one');containsCall(tokensList,'one');
        %OptimizeFunctionOnNextCall(containsCall);
        return containsCall(tokensList,'one');
    })()"#
        ),
        "true"
    );
    assert!(
        token_contains::FAST_CALLS.load(Relaxed) > before,
        "no actual fast entry"
    );
    assert!(
        fast_read_lifecycle::clean(scope),
        "fixture has pending native work"
    );
    let fast_before = token_contains::FAST_CALLS.load(Relaxed);
    sampler_diagnostics::begin(scope);
    assert_eq!(run(scope, "let tokenHits=0;for(let i=0;i<100;i++)tokenHits+=containsCall(tokensList,'one');String(tokenHits)"), "100");
    assert!(token_contains::FAST_CALLS.load(Relaxed) >= fast_before + 100);
    assert_eq!(
        sampler_diagnostics::finish(scope).flushes,
        0,
        "clean token reads flushed lifecycle work"
    );
    for length in [63, 64, 65] {
        let token = "a".repeat(length);
        assert_eq!(run(scope,&format!("tokensOwner.className='{token}'; %PrepareFunctionForOptimization(containsCall); containsCall(tokensList,'{token}'); %OptimizeFunctionOnNextCall(containsCall); 'ready'")),"ready");
        let before = token_contains::FAST_CALLS.load(Relaxed);
        assert_eq!(
            run(scope, &format!("containsCall(tokensList,'{token}')")),
            "true"
        );
        assert!(
            token_contains::FAST_CALLS.load(Relaxed) > before,
            "length{length} did not enter fast callback"
        );
    }
    assert_eq!(
        run(
            scope,
            "tokensOwner.className='é 漢'; containsCall(tokensList,'é')"
        ),
        "true"
    );
    let slow_before = token_contains::SLOW_CALLS.load(Relaxed);
    assert_eq!(run(scope, "containsCall(tokensList,'漢')"), "true");
    assert!(
        token_contains::SLOW_CALLS.load(Relaxed) > slow_before,
        "two-byte fallback not used"
    );
    let slow_before = token_contains::SLOW_CALLS.load(Relaxed);
    assert_eq!(
        run(
            scope,
            "containsCall(tokensList,{toString(){tokensOwner.className='new';return 'new'}})"
        ),
        "true"
    );
    assert!(
        token_contains::SLOW_CALLS.load(Relaxed) > slow_before,
        "object fallback not used"
    );
    branch_coverage::save(scope);
}

#[test]
fn token_contains_snapshot_keeps_external_references_and_private_brands() {
    tests::init_v8();
    snapshot_blob().expect("real browser snapshot");
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            SNAPSHOT_PATH_FOR_TEST.with(|flag| flag.set(self.0));
        }
    }
    let _restore = Restore(SNAPSHOT_PATH_FOR_TEST.with(|flag| flag.replace(true)));
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope,isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body>");
    install_chrome158_surface(scope);
    let actual: serde_json::Value =
        serde_json::from_str(&run(scope, include_str!("token_contains_0812_probe.js"))).unwrap();
    let expected: serde_json::Value = serde_json::from_str(include_str!(
        "../../../harness/dom-wpt/oracles/token-contains-0812-chrome158.json"
    ))
    .unwrap();
    assert_eq!(actual, expected["results"][0]["result"]);
    let before = token_contains::FAST_CALLS.load(std::sync::atomic::Ordering::Relaxed);
    assert_eq!(
        run(
            scope,
            r#"(()=>{const e=document.createElement('div');e.className='hit';const list=e.classList;const call=token=>list.contains(token);%PrepareFunctionForOptimization(call);call('hit');call('hit');%OptimizeFunctionOnNextCall(call);return call('hit')})()"#
        ),
        "true"
    );
    assert!(token_contains::FAST_CALLS.load(std::sync::atomic::Ordering::Relaxed) > before);
    branch_coverage::save(scope);
    reset();
}

#[test]
fn token_contains_optimized_bad_receiver_and_retired_owner_throw() {
    tests::init_v8();
    let isolate = &mut tests::plain_isolate();
    v8::scope!(let scope,isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_with_html_checked(scope, "<!doctype html><body><div id=e class=hit></div>");
    assert_eq!(
        run(
            scope,
            r#"globalThis.retainedTokens=document.getElementById('e').classList;
        globalThis.badList=Object.create(DOMTokenList.prototype);
        globalThis.tokenOp=DOMTokenList.prototype.contains;
        globalThis.tokenRead=(list,token)=>{try{return tokenOp.call(list,token)}catch(e){return e.name}};
        %PrepareFunctionForOptimization(tokenRead);tokenRead(badList,'hit');tokenRead(badList,'hit');
        %OptimizeFunctionOnNextCall(tokenRead);tokenRead(badList,'hit')"#
        ),
        "TypeError"
    );
    assert_eq!(run(scope,"%PrepareFunctionForOptimization(tokenRead);tokenRead(retainedTokens,'hit');%OptimizeFunctionOnNextCall(tokenRead);tokenRead(retainedTokens,'hit')"),"true");
    assert_eq!(run(scope, "tokenRead(retainedTokens,'')"), "false");
    // The same optimized function must reject a stale owner after host reset.
    reset();
    install_with_html_checked(scope, "<!doctype html><body><div class=hit></div>");
    assert_eq!(run(scope, "tokenRead(retainedTokens,'hit')"), "TypeError");
    branch_coverage::save(scope);
}

fn retire_tokens_during_coercion(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    if args.data().is_true() {
        collection_records::clear(scope);
    } else {
        reset();
        install_with_html_checked(scope, "<!doctype html><body>");
    }
    rv.set(v8::String::new(scope, "hit").unwrap().into());
}
#[test]
fn token_contains_host_retirement_during_coercion_fails_closed() {
    tests::init_v8();
    for clear_records in [false, true] {
        let isolate = &mut tests::plain_isolate();
        v8::scope!(let scope,isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_with_html_checked(scope, "<!doctype html><body><div id=e class=hit></div>");
        let data = v8::Boolean::new(scope, clear_records);
        let callback = v8::Function::builder(retire_tokens_during_coercion)
            .data(data.into())
            .build(scope)
            .unwrap();
        let global = context.global(scope);
        set_prop(scope, global, "retireTokensHost", callback.into());
        assert_eq!(
            run(
                scope,
                r#"(()=>{const list=document.getElementById('e').classList;try{list.contains({toString:retireTokensHost});return 'missed'}catch(e){return e.name}})()"#
            ),
            "TypeError"
        );
        branch_coverage::save(scope);
    }
}

#[test]
fn token_contains_fast_read_follows_foreign_owner_and_pending_mutation() {
    use std::sync::atomic::Ordering::Relaxed;
    tests::init_v8();
    let isolate = &mut tests::plain_isolate();
    v8::scope!(let scope,isolate);
    let parent = v8::Context::new(scope, Default::default());
    {
        let scope = &mut v8::ContextScope::new(scope, parent);
        install_with_html_checked(scope, "<!doctype html><body><div class=parent></div>");
    }
    let child = v8::Context::new(scope, Default::default());
    child.set_security_token(parent.get_security_token(scope));
    let list = {
        let scope = &mut v8::ContextScope::new(scope, child);
        install_independent_html_checked(
            scope,
            "<!doctype html><body><div id=e class=child></div>",
        );
        run(scope,"globalThis.foreignOwner=document.getElementById('e');globalThis.observed=0;new MutationObserver(()=>observed++).observe(foreignOwner,{attributes:true});'ready'");
        let object = child.global(scope);
        let owner = get_prop(scope, object, "foreignOwner")
            .unwrap()
            .to_object(scope)
            .unwrap();
        get_prop(scope, owner, "classList").unwrap()
    };
    let scope = &mut v8::ContextScope::new(scope, parent);
    let global = parent.global(scope);
    set_prop(scope, global, "foreignTokens", list);
    let before = token_contains::FAST_CALLS.load(Relaxed);
    assert_eq!(
        run(
            scope,
            r#"(()=>{const op=DOMTokenList.prototype.contains;globalThis.foreignRead=token=>op.call(foreignTokens,token);%PrepareFunctionForOptimization(foreignRead);foreignRead('child');foreignRead('child');%OptimizeFunctionOnNextCall(foreignRead);return foreignRead('child')})()"#
        ),
        "true"
    );
    assert!(token_contains::FAST_CALLS.load(Relaxed) > before);
    {
        let scope = &mut v8::ContextScope::new(scope, child);
        let global = child.global(scope);
        let owner = get_prop(scope, global, "foreignOwner")
            .unwrap()
            .to_object(scope)
            .unwrap();
        let _dom = DomScope::for_object(scope, owner);
        let handle = handle_of(scope, owner).unwrap();
        with_tree_mut(|tree| tree.set_attribute(handle, "class", "updated"));
    }
    scope.low_memory_notification();
    assert_eq!(run(scope, "foreignRead('updated')"), "true");
    assert_eq!(run(scope, "foreignRead('parent')"), "false");
    branch_coverage::save(scope);
    let scope = &mut v8::ContextScope::new(scope, child);
    assert_eq!(run(scope, "String(observed)"), "1");
    branch_coverage::save(scope);
}
