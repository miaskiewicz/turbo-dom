use super::*;

#[test]
fn iframe_private_identity_tracks_connection_lifetime() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    let src = v8::String::new(scope, r#"(() => {
      const fail = name => { throw Error(name); };
      const frame = document.createElement('iframe');
      if (Object.hasOwn(frame, 'contentWindow') || Object.hasOwn(frame, 'contentDocument')) fail('own descriptors');
      if (frame.contentWindow !== null || frame.contentDocument !== null) fail('detached');
      document.body.append(frame);
      const first = frame.contentWindow, oldDocument = frame.contentDocument;
      if (!first || frame.contentWindow !== first || frame.contentDocument !== first.document) fail('connected');
      frame.__realm = {fake:true}; frame.__iframeWired = true;
      Object.defineProperty(frame, 'isConnected', {get(){throw Error('guest connected')}});
      if (frame.contentWindow !== first) fail('forged');
      const peer = document.createElement('div'); document.body.append(peer);
      document.body.moveBefore(frame, peer);
      if (frame.contentWindow !== first) fail('moveBefore');
      frame.remove(); document.body.append(frame);
      const second = frame.contentWindow;
      if (!second || second === first) fail('reinsert');
      if (oldDocument.defaultView !== null || first.frameElement !== null) fail('retired');
      const orphan = oldDocument.createElement('iframe'); oldDocument.body.append(orphan);
      if (orphan.contentWindow !== null) fail('retired nested');
      const holder = document.createElement('div'); document.body.append(holder); holder.append(frame);
      const third = frame.contentWindow;
      holder.remove(); document.body.append(holder);
      if (!frame.contentWindow || frame.contentWindow === third) fail('ancestor');
      const host = document.createElement('div'); document.body.append(host);
      const shadow = host.attachShadow({mode:'closed'}); shadow.append(frame);
      const fourth = frame.contentWindow;
      host.remove(); document.body.append(host);
      if (!frame.contentWindow || frame.contentWindow === fourth) fail('shadow');
      const current = frame.contentWindow;
      try { frame.append(host); } catch (_) {}
      if (frame.contentWindow !== current) fail('failed mutation');
      const carrier = document.createElement('iframe'); document.body.append(carrier);
      const other = carrier.contentWindow;
      other.document.body.append(frame);
      const adopted = frame.contentWindow;
      const foreignGetter = Object.getOwnPropertyDescriptor(other.HTMLIFrameElement.prototype, 'contentWindow').get;
      if (!adopted || adopted === current || foreignGetter.call(frame) !== adopted) fail('cross-realm adoption');
      document.body.append(frame);
      if (!frame.contentWindow || frame.contentWindow === adopted) fail('return adoption');
      const parser = document.createElement('div'); parser.innerHTML = '<iframe></iframe>'; document.body.append(parser);
      if (!parser.firstChild.contentWindow) fail('parsed');
      const inert = document.implementation.createHTMLDocument('');
      const dormant = inert.createElement('iframe'); inert.body.append(dormant);
      if (dormant.contentWindow !== null) fail('inert');
      return true;
    })()"#).unwrap();
    v8::tc_scope!(let catch, scope);
    let value = v8::Script::compile(catch, src, None)
        .and_then(|code| code.run(catch))
        .unwrap_or_else(|| {
            panic!(
                "{}",
                crate::browser_env::crate_surface::harness_tests::thrown(catch.exception(), catch)
            )
        });
    assert!(value.is_true());
    reset();
}

#[test]
fn iframe_private_identity_survives_snapshot_rehydration() {
    tests::init_v8();
    snapshot_blob().expect("browser environment snapshot");
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            SNAPSHOT_PATH_FOR_TEST.with(|value| value.set(self.0));
        }
    }
    let previous = SNAPSHOT_PATH_FOR_TEST.with(|value| value.replace(true));
    let _restore = Restore(previous);
    iframe_private_identity_tracks_connection_lifetime();
}

#[test]
fn retained_frame_document_preserves_identity_across_gc() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    let setup = v8::String::new(scope, "(()=>{const frame=document.createElement('iframe');document.body.append(frame);globalThis.keptDoc=frame.contentDocument;const unheld=document.createElement('iframe');unheld.id='unheld';document.body.append(unheld);unheld.contentWindow.marker='alive';})()").unwrap();
    v8::Script::compile(scope, setup, None)
        .unwrap()
        .run(scope)
        .unwrap();
    scope.low_memory_notification();
    scope.low_memory_notification();
    let check = v8::String::new(scope, "(()=>{const frame=document.querySelector('iframe');return frame.contentDocument===keptDoc && keptDoc.defaultView===frame.contentWindow && keptDoc.defaultView.frameElement===frame && document.getElementById('unheld').contentWindow.marker==='alive';})()").unwrap();
    let result = v8::Script::compile(scope, check, None)
        .unwrap()
        .run(scope)
        .unwrap();
    assert!(result.is_true());
    reset();
}

#[test]
fn iframe_tracking_exhaustion_does_not_expose_stale_windows() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    let setup = v8::String::new(scope, "globalThis.a=document.createElement('iframe');globalThis.b=document.createElement('iframe');document.body.append(a,b);globalThis.ad=a.contentDocument;globalThis.bd=b.contentDocument;").unwrap();
    v8::Script::compile(scope, setup, None)
        .unwrap()
        .run(scope)
        .unwrap();
    let global = context.global(scope);
    let frame = v8::Local::<v8::Object>::try_from(get_prop(scope, global, "a").unwrap()).unwrap();
    {
        let _owner = DomScope::for_object(scope, frame);
        frame_identity::exhaust_for_test(handle_of(scope, frame).unwrap());
    }
    let check = v8::String::new(scope, "(()=>{let errors=[];for(const f of [a,b])try{errors.push(typeof f.contentWindow)}catch(e){errors.push(e.name)}return JSON.stringify([errors,ad.defaultView===null,bd.defaultView===null]);})()").unwrap();
    let answer = v8::Script::compile(scope, check, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .to_rust_string_lossy(scope);
    assert_eq!(
        answer,
        r#"[["NotSupportedError","NotSupportedError"],true,true]"#
    );
    reset();
}

#[test]
fn reinstall_retires_old_frame_tree_identity() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(
        scope,
        "<!doctype html><body><iframe id=old></iframe></body>",
    );
    let setup = v8::String::new(scope, "globalThis.oldFrameDocument=document.getElementById('old').contentDocument;globalThis.oldFrameWindow=oldFrameDocument.defaultView;").unwrap();
    v8::Script::compile(scope, setup, None)
        .unwrap()
        .run(scope)
        .unwrap();
    crate::browser_env::install_independent_html_checked(
        scope,
        "<!doctype html><body><iframe id=new></iframe></body>",
    );
    let check = v8::String::new(scope, "oldFrameDocument.defaultView===null && document.getElementById('new').contentWindow!==oldFrameWindow").unwrap();
    assert!(v8::Script::compile(scope, check, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .is_true());
    reset();
}

#[test]
fn document_open_retires_nested_frame_contexts() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    let source = v8::String::new(scope, r#"(() => {
      const frame = document.createElement('iframe'); document.body.append(frame);
      const oldWindow = frame.contentWindow, oldDocument = frame.contentDocument;
      document.open(); document.write('<!doctype html><body><p>new</p></body>'); document.close();
      return oldDocument.defaultView === null && oldWindow.frameElement === null && frame.contentWindow === null;
    })()"#).unwrap();
    v8::tc_scope!(let catch, scope);
    let result = v8::Script::compile(catch, source, None)
        .and_then(|code| code.run(catch))
        .unwrap_or_else(|| {
            panic!(
                "{}",
                crate::browser_env::crate_surface::harness_tests::thrown(catch.exception(), catch)
            )
        });
    assert!(result.is_true());
    reset();
}

#[test]
fn iframe_setup_uses_captured_basic_intrinsics() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    let source = v8::String::new(scope, r#"(() => {
      const frame=document.createElement('iframe');frame.setAttribute('src','https://example.test/a');document.body.append(frame);
      const define=Object.defineProperty, get=Object.getOwnPropertyDescriptor;
      const targets=[[Object,'assign'],[Object,'defineProperty'],[Array.prototype,'forEach'],[Array.prototype,Symbol.iterator],[RegExp.prototype,'exec'],[String.prototype,'split'],[String.prototype,'replace']];
      const saved=[]; for(let i=0;i<targets.length;i++) saved[i]=get(targets[i][0],targets[i][1]);
      let calls=0, result=false, failure;
      const poison=()=>{calls++;throw Error('page intrinsic')};
      for(const key of ['src','srcdoc','name','getAttribute']) define(frame,key,{configurable:true,get:poison});
      try {
        for(let i=0;i<targets.length;i++) define(targets[i][0],targets[i][1],{...saved[i],value:poison});
        result=!!frame.contentWindow;
      } catch(error) { failure=error.message; }
      finally { for(let i=0;i<targets.length;i++) define(targets[i][0],targets[i][1],saved[i]); }
      if(!result || calls) throw Error('setup hooks '+calls+' '+failure);
      return true;
    })()"#).unwrap();
    v8::tc_scope!(let catch, scope);
    let result = v8::Script::compile(catch, source, None)
        .and_then(|code| code.run(catch))
        .unwrap_or_else(|| {
            panic!(
                "{}",
                crate::browser_env::crate_surface::harness_tests::thrown(catch.exception(), catch)
            )
        });
    assert!(result.is_true());
    reset();
}

#[test]
fn frame_identity_fragment_and_nested_retirement_are_independent() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body>");
    let source = v8::String::new(scope, r#"(() => {
      const template = document.createElement('template');
      template.innerHTML = '<iframe></iframe>';
      document.body.append(template);
      const dormant = template.content.firstChild;
      if (dormant.contentWindow !== null) throw Error('template realm');
      const fragment = document.createDocumentFragment();
      fragment.append(dormant);
      if (dormant.contentDocument !== null) throw Error('fragment realm');
      document.body.append(fragment);
      const parent = dormant.contentWindow;
      const nested = parent.document.createElement('iframe');
      parent.document.body.append(nested);
      const child = nested.contentWindow, childDoc = child.document;
      const sibling = document.createElement('iframe'); document.body.append(sibling);
      const siblingWindow = sibling.contentWindow;
      dormant.remove();
      if (childDoc.defaultView !== null || child.frameElement !== null) throw Error('nested retirement');
      if (nested.contentWindow !== null || nested.contentDocument !== null) throw Error('retired ancestry');
      if (sibling.contentWindow !== siblingWindow) throw Error('sibling retirement');
      document.body.append(dormant);
      if (dormant.contentWindow === parent) throw Error('parent reuse');
      if (nested.contentWindow !== null) throw Error('old child revival');
      return siblingWindow.document.defaultView === siblingWindow;
    })()"#).unwrap();
    v8::tc_scope!(let scope, scope);
    let answer = v8::Script::compile(scope, source, None)
        .and_then(|code| code.run(scope))
        .unwrap_or_else(|| panic!("{}", scope.exception().unwrap().to_rust_string_lossy(scope)));
    assert!(answer.is_true());
    reset();
}
