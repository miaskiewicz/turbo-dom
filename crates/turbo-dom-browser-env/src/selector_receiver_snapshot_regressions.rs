//! Scratch test module: place beside startup_snapshot_tests.rs and add a #[path] mod in browser_env.rs.
use super::*;

struct SnapshotPathGuard;
impl Drop for SnapshotPathGuard {
    fn drop(&mut self) {
        SNAPSHOT_PATH_FOR_TEST.with(|enabled| enabled.set(false));
    }
}

fn eval_bool(scope: &mut v8::PinScope, source: &str) -> bool {
    let source = v8::String::new(scope, source).unwrap();
    v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .boolean_value(scope)
}

#[test]
fn fragment_query_native_is_private_and_cross_realm_after_snapshot() {
    tests::init_v8();
    let blob = snapshot_blob_with(|_| {}).expect("all callbacks registered");
    let isolate = &mut v8::Isolate::new(blob.create_params());
    SNAPSHOT_PATH_FOR_TEST.with(|enabled| enabled.set(true));
    let _snapshot_path = SnapshotPathGuard;
    {
        v8::scope!(let scope, isolate);
        let parent = v8::Context::from_snapshot(scope, SNAPSHOT_WINDOW_CONTEXT, Default::default())
            .expect("window snapshot");
        let scope = &mut v8::ContextScope::new(scope, parent);
        crate::browser_env::install_with_html_checked(scope, "<body><div id=host></div></body>");
        assert!(eval_bool(
            scope,
            r#"(() => {
            const host=document.getElementById('host');
            const nodes=[document.body,document.createElementNS('http://www.w3.org/2000/svg','svg'),document.createElementNS('http://www.w3.org/1998/Math/MathML','math'),document.createDocumentFragment(),host.attachShadow({mode:'open'})];
            return nodes.every(node=>!Object.hasOwn(node,'__fragmentQuerySelector') && !Reflect.ownKeys(node).includes('__fragmentQuerySelector') && !('__fragmentQuerySelector' in node)) &&
              !('__fragmentQuerySelector' in Element.prototype) && !('__fragmentQuerySelector' in DocumentFragment.prototype) &&
              Element.prototype.querySelector.name==='querySelector' && Element.prototype.querySelector.length===1 &&
              DocumentFragment.prototype.querySelector.name==='querySelector' && DocumentFragment.prototype.querySelector.length===1 &&
              !Object.hasOwn(Element.prototype.querySelector,'prototype') && !Object.hasOwn(DocumentFragment.prototype.querySelector,'prototype');
        })()"#
        ));
        let child = v8::Context::from_snapshot(scope, SNAPSHOT_WINDOW_CONTEXT, Default::default())
            .expect("second window snapshot");
        child.set_security_token(parent.get_security_token(scope));
        {
            let scope = &mut v8::ContextScope::new(scope, child);
            crate::browser_env::install_independent_html_checked(
                scope,
                "<body><span id=child-target></span></body>",
            );
        }
        let key = v8::String::new(scope, "childRealm").unwrap();
        parent
            .global(scope)
            .set(scope, key.into(), child.global(scope).into());
        assert!(eval_bool(
            scope,
            r#"(() => {
            const parentFragment=document.createDocumentFragment();
            const parentElement=document.createElement('em');parentFragment.append(parentElement);
            const childFragment=childRealm.document.createDocumentFragment();
            const childElement=childRealm.document.createElement('strong');childFragment.append(childElement);
            const parentMethod=DocumentFragment.prototype.querySelector;
            const childMethod=childRealm.DocumentFragment.prototype.querySelector;
            const parentElementMethod=Element.prototype.querySelector;
            const childElementMethod=childRealm.Element.prototype.querySelector;
            const rejects=(call)=>{try{call();return false}catch(error){return error.name==='TypeError'&&error.message==='Illegal invocation'}};
            const poison={toString(){throw Error('converted before brand')}};
            return parentMethod.call(childFragment,'strong')===childElement &&
              childMethod.call(parentFragment,'em')===parentElement &&
              parentElementMethod.call(childElement,'#child-target')===null &&
              childElementMethod.call(parentElement,'em')===null &&
              rejects(()=>parentMethod.call(childElement,poison)) &&
              rejects(()=>childMethod.call(parentElement,poison)) &&
              rejects(()=>parentElementMethod.call(childFragment,poison)) &&
              rejects(()=>childElementMethod.call(parentFragment,poison)) &&
              !Object.hasOwn(childFragment,'__fragmentQuerySelector') &&
              !Object.hasOwn(childElement,'__fragmentQuerySelector');
        })()"#
        ));
    }
    reset();
    clear_interface_records(isolate);
}

#[test]
fn plain_shadow_host_query_matches_chrome158() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_with_html_checked(scope, "<body></body>");
    assert!(eval_bool(
        scope,
        r#"(() => {
      const host = document.createElement('section'); host.className='foo'; document.body.append(host);
      host.innerHTML = '<article id=light></article>';
      const shadow = host.attachShadow({mode:'open'}); shadow.innerHTML = '<article><b></b></article>';
      const article = shadow.querySelector('article'), b = shadow.querySelector('b');
      return shadow.querySelector(':host') === null && shadow.querySelector(':host > article') === article &&
        shadow.querySelector(':host article') === article && shadow.querySelector(':host > article > b') === b &&
        shadow.querySelector(':is(:host) > article') === article && shadow.querySelector('section > article') === null &&
        shadow.querySelector('body :host > article') === null && shadow.querySelector(':scope > article') === null &&
        !host.matches(':host') && document.querySelector(':host > article') === null &&
        shadow.querySelectorAll(':host > article').length === 1 &&
        shadow.querySelector(':host.foo > article') === null &&
        shadow.querySelector('*:host > article') === null &&
        shadow.querySelector(':is(*:host) > article') === null &&
        shadow.querySelector('*:is(:host) > article') === article &&
        shadow.querySelector(':is(:host#missing, .foo) > article') === null &&
        shadow.querySelector(':where(:host#missing, .foo) > article') === null &&
        shadow.querySelector(':is(:host#missing, :host) > article') === article;
    })()"#
    ));
    reset();
}

#[test]
fn functional_shadow_host_queries_match_chrome158() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_with_html_checked(scope, "<body></body>");
    assert!(eval_bool(
        scope,
        r#"(() => {
      const host = document.createElement('section'); host.id='h'; host.className='foo'; document.body.append(host);
      const shadow = host.attachShadow({mode:'open'}); shadow.innerHTML = '<article><b></b></article>';
      const article=shadow.querySelector('article'), b=shadow.querySelector('b');
      const other=document.createElement('section'); other.id='\u{1f600}'; document.body.append(other);
      const closed=other.attachShadow({mode:'closed'}); closed.innerHTML='<i></i>'; const item=closed.firstElementChild;
      const literal=closed.querySelector(':host(#\u{1f600}) > i')===item;
      const escaped=closed.querySelector(':host(#\\1f600 ) > i')===item && item.matches(':host(#\\1f600 ) > i');
      const wrap=document.createElement('div'); document.body.append(wrap); wrap.append(other);
      const moved=closed.querySelector(':host(#\\1f600 ) > i')===item;
      const syntax = selector => { try { shadow.querySelector(selector); return false; } catch(e) { return e.name === 'SyntaxError'; } };
      return literal && escaped && moved && syntax(':host() > article') && syntax(':host(.foo, .bar) > article') &&
        syntax(':host(.foo article) > article') && shadow.querySelector(':host(:scope) > article')===null &&
        shadow.querySelector(':host(:is(.foo)) > article')===article &&
        shadow.querySelector(':host(:not(.bar)) > article')===article &&
        shadow.querySelector(':host(:host) > article')===null &&
        shadow.querySelector(':host(.foo) > article')===article &&
        shadow.querySelector(':host(.bar) > article')===null &&
        shadow.querySelector(':host(#h) > article')===article &&
        shadow.querySelector(':is(:host(.bar), .foo) > article')===null &&
        shadow.querySelector(':is(:host(.foo), .bar) > article')===article &&
        shadow.querySelector(':host(.foo).foo > article')===null &&
        article.matches(':host(.foo) > article') && b.matches(':host(.foo) > article > b') &&
        b.closest(':host(.foo) > article')===article &&
        article.querySelector(':host(.foo) > article > b')===null;
    })()"#
    ));
    reset();
}
