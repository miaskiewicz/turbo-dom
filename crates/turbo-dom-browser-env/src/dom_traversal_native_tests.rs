//! Private registry inputs must not prevent live iterators from following removals.
use super::*;

#[test]
fn malformed_and_foreign_registry_entries_do_not_break_removal() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(
        scope,
        "<!doctype html><body><i id=a></i><b id=b></b>",
    );
    let foreign = v8::Context::new(scope, Default::default());
    let foreign_document = {
        let foreign_scope = &mut v8::ContextScope::new(scope, foreign);
        crate::browser_env::install_independent_html_checked(
            foreign_scope,
            "<!doctype html><body>",
        );
        let global = foreign.global(foreign_scope);
        get_prop(foreign_scope, global, "document").unwrap()
    };
    let global = context.global(scope);
    set_prop(scope, global, "foreignDocument", foreign_document);
    bind_method(scope, global, "registryInput", dispatch);
    let source = v8::String::new(
        scope,
        r#"(() => {
      registryInput('unknown'); registryInput('register', null);
      globalThis.registryStates = [
        {}, {root:null}, {root:{}}, {root:document},
        {root:document,reference:null}, {root:document,reference:{}},
        {root:foreignDocument,reference:foreignDocument}
      ];
      for (const state of registryStates) registryInput('register', state);
      const a=document.getElementById('a'), b=document.getElementById('b');
      const iterator=document.createNodeIterator(document.body);
      if(iterator.nextNode()!==document.body || iterator.nextNode()!==a) return false;
      a.remove();
      return iterator.referenceNode===document.body && iterator.nextNode()===b;
    })()"#,
    )
    .unwrap();
    assert!(v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .is_true());
    branch_coverage::save(scope);
    reset();
}

#[test]
fn document_get_element_by_id_ignores_empty_id_after_conversion() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(
        scope,
        "<!doctype html><body><div id=''></div><div id='ok'></div>",
    );
    let source = v8::String::new(
        scope,
        r#"(() => {
      let calls = 0;
      const value = { toString() { calls++; return ''; } };
      const ok = document.getElementById('ok');
      if (document.getElementById(value) !== null || calls !== 1 || !ok) return false;
      ok.id = '';
      return document.getElementById('') === null && document.getElementById('ok') === null;
    })()"#,
    )
    .unwrap();
    assert!(v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .is_true());
    reset();
}

#[test]
fn iterator_retargets_in_flight_candidates_and_keeps_removed_roots() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    let source = v8::String::new(scope, r#"(()=>{
      const outer=document.createElement('div'),root=document.createElement('div'),a=document.createElement('i'),b=document.createElement('b'),c=document.createElement('u');outer.append(root);document.body.append(outer);root.append(a,b,c);
      let armed=false;const it=document.createNodeIterator(root,NodeFilter.SHOW_ELEMENT,{acceptNode(node){if(armed&&node===b){b.remove();armed=false}return NodeFilter.FILTER_ACCEPT}});
      if(it.nextNode()!==root||it.nextNode()!==a)throw Error('initial');
      armed=true;if(it.nextNode()!==b||it.referenceNode!==a||it.pointerBeforeReferenceNode||it.nextNode()!==c)throw Error('accepted removal');
      const rooted=document.createNodeIterator(root);rooted.nextNode();outer.remove();if(rooted.referenceNode!==root)throw Error('removed ancestor');
      const s=document.createElement('div'),x=document.createElement('i'),y=document.createElement('b'),z=document.createElement('u');s.append(x,y,z);
      let active=false;const skipped=document.createNodeIterator(s,NodeFilter.SHOW_ELEMENT,{acceptNode(node){if(active&&node===y){y.remove();return NodeFilter.FILTER_REJECT}return NodeFilter.FILTER_ACCEPT}});
      skipped.nextNode();skipped.nextNode();active=true;if(skipped.nextNode()!==z||skipped.referenceNode!==z)throw Error('rejected removal');
      const t=document.createElement('div'),t1=document.createElement('i'),t2=document.createElement('b'),t3=document.createElement('u');t.append(t1,t2,t3);
      let throwing=false;const ti=document.createNodeIterator(t,1,{acceptNode(n){if(throwing&&n===t2){t2.remove();throw Error('hit')}return 1}});ti.nextNode();ti.nextNode();throwing=true;let caught=false;try{ti.nextNode()}catch(e){caught=e.message==='hit'}if(!caught||ti.referenceNode!==t1||ti.nextNode()!==t3)throw Error('throwing filter');
      const r=document.createElement('div'),r1=document.createElement('i');r.append(r1);let recursive='unset',ri;ri=document.createNodeIterator(r,1,{acceptNode(n){if(n===r1){try{recursive=ri.nextNode()===null?'null':'node'}catch(e){recursive=e.name}}return 1}});ri.nextNode();ri.nextNode();if(recursive!=='InvalidStateError')throw Error('recursive end');
      const q=document.createElement('div'),q1=document.createElement('i'),q2=document.createElement('b');q.append(q1,q2);document.body.append(q);const qi=document.createNodeIterator(q);qi.nextNode();qi.nextNode();qi.nextNode();const other=document.implementation.createHTMLDocument('');other.body.append(q);q2.remove();if(qi.referenceNode!==q1)throw Error('adopted root');
      return true;
    })()"#).unwrap();
    let scope = std::pin::pin!(v8::TryCatch::new(scope));
    let scope = &mut scope.init();
    let result = v8::Script::compile(scope, source, None).and_then(|script| script.run(scope));
    if !result.is_some_and(|value| value.is_true()) {
        let error = scope
            .exception()
            .map(|value| value.to_rust_string_lossy(scope));
        panic!("iterator fixture failed: {error:?}");
    }
    reset();
}
