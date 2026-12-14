//! Private registry inputs must not prevent live iterators from following removals.
use super::*;

#[test]
fn malformed_and_foreign_registry_entries_do_not_break_removal() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body><i id=a></i><b id=b></b>");
    let foreign = v8::Context::new(scope, Default::default());
    let foreign_document = {
        let foreign_scope = &mut v8::ContextScope::new(scope, foreign);
        crate::browser_env::install_independent_html_checked(foreign_scope, "<!doctype html><body>");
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
