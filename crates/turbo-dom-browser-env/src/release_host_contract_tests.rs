//! Host fallback contracts, separate from Chrome's connected browser behavior.
use super::*;

fn assert_script(scope: &mut v8::PinScope, source: &str) {
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(scope, source).unwrap();
    let value = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    assert!(value.is_true());
}

#[test]
fn platform_install_guards_and_backend_failure_preserve_state() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body>");
    crate::browser_env::run_js_checked(scope, "globalThis.hostNs=__tsNs;globalThis.savedMake=__tsNs.makeNativeFunction;__tsNs.makeNativeFunction=null;");
    crate::browser_env::run_js_checked(scope, include_str!("platform_globals.js"));
    crate::browser_env::run_js_checked(scope, "hostNs.makeNativeFunction=savedMake;");
    crate::browser_env::run_js_checked(scope, include_str!("platform_globals.js"));
    let global = context.global(scope);
    bind_method(scope, global, "__urlNative", native_url_dispatch);
    crate::browser_env::run_js_checked(
        scope,
        r#"globalThis.Blob=class Blob {};globalThis.MediaSource=class MediaSource {};
      globalThis.backend=__urlNative;
      globalThis.__urlNative=function(op,...args){if(op==='setMember'||op==='setQuery')return null;return backend(op,...args)};"#,
    );
    crate::browser_env::run_js_checked(scope, include_str!("platform_globals.js"));
    assert_script(
        scope,
        r#"(() => {
      const u=new URL('https://x.test/?a=b'), old=u.href;
      u.hash='changed';u.searchParams.append('c','d');
      if(u.href!==old)return false;
      const a=URL.createObjectURL(new Blob()),b=URL.createObjectURL(new MediaSource());
      if(!a.startsWith('blob:')||!b.startsWith('blob:')||a===b)return false;
      for(const value of [null,1,()=>{},{}]){try{URL.createObjectURL(value);return false}catch(e){if(e.name!=='TypeError')return false}}
      return backend('parse','https://x.test',null)!==null;
    })()"#,
    );
    branch_coverage::save(scope);
    reset();
}

#[test]
fn viewport_install_fallback_and_stale_host_listener_are_safe() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body>");
    crate::browser_env::run_js_checked(scope, "globalThis.hostNs=__tsNs;globalThis.savedET=EventTarget;hostNs.eventTargetConstructor=null;globalThis.EventTarget=null;");
    crate::browser_env::run_js_checked(scope, include_str!("visual_viewport.js"));
    crate::browser_env::run_js_checked(
        scope,
        r#"globalThis.EventTarget=savedET;
      globalThis.savedAdd=savedET.prototype.addEventListener;
      savedET.prototype.addEventListener=function(type,callback,...args){globalThis.hostListener=callback;return Reflect.apply(savedAdd,this,[type,callback,...args])};"#,
    );
    crate::browser_env::run_js_checked(scope, include_str!("visual_viewport.js"));
    assert_script(
        scope,
        r#"(() => {
      visualViewport.onresize=()=>{};
      Reflect.apply(hostListener,{},[new Event('resize')]);
      visualViewport.onresize=null;
      Reflect.apply(hostListener,visualViewport,[new Event('resize')]);
      return visualViewport.onresize===null;
    })()"#,
    );
    branch_coverage::save(scope);
    reset();
}

fn allocation_result_probe(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let value = if args.get(0).is_true() {
        v8::String::new(scope, "{\"ok\":true}")
    } else {
        None
    };
    set_url_json_value(&mut rv, value);
}

#[test]
fn url_json_result_handles_injected_allocation_failure() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    let global = context.global(scope);
    bind_method(scope, global, "allocationResult", allocation_result_probe);
    assert_script(
        scope,
        "allocationResult(false)===undefined && allocationResult(true)==='{\"ok\":true}'",
    );
    reset();
}

#[test]
fn private_css_helpers_reject_malformed_records_and_keep_fallbacks() {
    tests::init_v8();
    // Private unit exports are a bootstrap option, absent from the shared snapshot.
    let isolate = &mut tests::plain_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    branch_coverage::with_private_unit_hooks(|| {
        crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body>")
    });
    crate::browser_env::run_js_checked(scope, "globalThis.unitHooks=__tsNs.branchContractHooks;globalThis.exportFrames=__tsNs.cssKeyframes");
    assert_script(
        scope,
        r#"(() => {
      const h=unitHooks,s=document.createElement('style');document.head.append(s);
      s.textContent='@media all {} @page {} @keyframes k {} @layer a; div {}';
      const sheet=s.sheet,k=sheet.cssRules[2],layer=sheet.cssRules[3],style=sheet.cssRules[4];
      if(h.atRuleRecord(k).atRule!=='keyframes')return false;
      try{h.groupRecord({});return false}catch(e){if(e.name!=='TypeError')return false}
      try{h.groupRecord(sheet.cssRules[0],{supports:1});return false}catch(e){if(e.name!=='TypeError')return false}
      if(h.groupRecord(sheet.cssRules[1]).atRule!=='page')return false;
      try{h.atRuleRecord(k,'page');return false}catch(e){if(e.name!=='TypeError')return false}
      try{h.groupRecord(layer);return false}catch(e){if(e.name!=='TypeError')return false}
      try{h.groupRecord(style);return false}catch(e){if(e.name!=='TypeError')return false}
      if(h.cssRuleTextGrouping({kind:null,prelude:'fallback',cssRules:h.cssList()})!=='fallback {\n}')return false;
      if(h.makeKeyframeRule(sheet,null,'bad','')!==null)return false;
      if(h.makeKeyframeRule(sheet,null,'0%','').parentRule!==null)return false;
      const ctx=document.createElement('canvas').getContext('2d');
      if(ctx.clip()!==undefined)return false;
      h.cssItems(h.cssRuleRecord(k).cssRules).push(style);
      if(exportFrames(document.body).k.length!==0)return false;
      h.cssItems(h.cssRuleRecord(k).cssRules).push(h.makeKeyframeRule(sheet,k,'0%','opacity:.5'));
      const frames=exportFrames(document.body).k;
      if(frames.length!==1||frames[0].selector!=='0%'||frames[0].values[0][0]!=='opacity')return false;
      const counter={descriptors:{order:[],map:{}}};
      h.counterStyleSet(counter,'system','symbolic');h.counterStyleSet(counter,'system','numeric');
      if(counter.descriptors.map.system!=='symbolic')return false;
      h.counterStyleSet(counter,'system','');h.counterStyleSet(counter,'system','');
      if(counter.descriptors.order.length!==1)return false;
      const frame={};h.fillKeyframesRule(frame,'@keyframes test','opacity:0; bad{opacity:0}',sheet);
      if(frame.cssRules.length!==0)return false;
      const page={};h.fillPageRule(page,'@page','margin:1px;@top-left{content:"x"}color:red;',sheet);
      if(page.style.margin!=='1px'||page.style.color!=='red'||page.cssRules.length!==1)return false;
      const margin=h.makeMarginRule(sheet,null,'@top-left','content:"x"');
      if(margin.parentRule!==null)return false;
      const property={};h.fillPropertyRule(property,'@property --x','inherits:false');
      if(property.syntax!==''||property.initialValue!=='')return false;
      const descriptors=h.parseAtRuleDescriptors(':bad; empty;system:cyclic;system:numeric;;');
      if(descriptors.order.length!==1||descriptors.map.system!=='numeric')return false;
      const list=h.cssList();h.cssPushStatementRule(list,'@unknown x;',sheet,null);
      h.cssPushStatementRule(list,'@namespace broken',sheet,null);
      if(list.length!==0||h.cssNamespaceRule('broken',sheet,null)!==null)return false;
      const unknown={};h.fillAtRule(unknown,'@unknown','',sheet,style);
      if(unknown.cssRules.length!==0)return false;
      return true;
    })()"#,
    );
    branch_coverage::save(scope);
    reset();
}

#[test]
fn surface_fallbacks_handle_failed_host_accessors_and_stale_handlers() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body>");
    crate::browser_env::run_js_checked(scope, EMBEDDER_STANDINS);
    crate::browser_env::run_js_checked(
        scope,
        r#"globalThis.hostNs=__tsNs;globalThis.savedAccessor=__tsNs.domAccessor;
      globalThis.accessorFault='native';globalThis.parentFault=false;globalThis.parentReads=0;
      __tsNs.domAccessor=function(name,...args){
        const getter=savedAccessor(name,...args);
        if(name==='localName')return function(){return accessorFault==='native'?Reflect.apply(getter,this,[]):accessorFault};
        if(name==='parentNode')return function(){if(parentFault)return ++parentReads===3?null:document.body;return Reflect.apply(getter,this,[])};
        return getter;
      };
      globalThis.savedAdd=EventTarget.prototype.addEventListener;
      EventTarget.prototype.addEventListener=function(type,callback,...args){globalThis.hostListener=callback;return Reflect.apply(savedAdd,this,[type,callback,...args])};
      Object.defineProperty(HTMLTemplateElement.prototype,'content',{configurable:true,get(){return null}});"#,
    );
    branch_coverage::with_private_unit_hooks(|| install_chrome158_surface(scope));
    crate::browser_env::run_js_checked(
        scope,
        "globalThis.surfaceHooks=__tsNs.surfaceContractHooks",
    );
    assert_script(
        scope,
        r#"(() => {
      const h=surfaceHooks,el=document.createElement('div'),template=document.createElement('template');
      if(h.contentHost(template)!==template)throw new Error("template host fallback");
      accessorFault='';if(h.contextTag(el)!=='div')throw new Error("empty host local name");
      accessorFault=7;if(h.contextTag(el)!=='div')throw new Error("non-string host local name");
      accessorFault='native';if(h.contextTag(el)!=='div')throw new Error("native local name");
      // A host accessor can lose the parent between admission and context selection.
      document.body.append(el);parentFault=true;
      const writer=el.streamBeforeHTMLUnsafe().getWriter();parentFault=false;
      if(parentReads!==4||el.parentNode!==document.body)throw new Error("stream context fallback");
      writer.close();
      document.oninstallresult=()=>false;const callback=hostListener;
      Reflect.apply(callback,{},[new Event('installresult',{cancelable:true})]);
      document.oninstallresult=null;
      Reflect.apply(callback,document,[new Event('installresult',{cancelable:true})]);
      const fresh=document.implementation.createHTMLDocument('');
      if(fresh.body.onload!==null)throw new Error("inert body handler default");
      fresh.body.onload=()=>{};if(fresh.body.onload!==null)throw new Error("inert body handler assignment");
      delete globalThis.onmessage;if(document.body.onmessage!==null)throw new Error("missing window handler");
      return true;
    })()"#,
    );
    // Reinstall this configurable member after the host listener wrapper is set.
    crate::browser_env::run_js_checked(
        scope,
        "delete HTMLBodyElement.prototype.ongamepadconnected",
    );
    crate::browser_env::run_js_checked(scope, include_str!("html_reflections.js"));
    assert_script(
        scope,
        r#"(() => {
      const body=document.body;body.ongamepadconnected=()=>false;
      const callback=hostListener,event=new Event('gamepadconnected',{cancelable:true});
      Reflect.apply(callback,body,[event]);if(!event.defaultPrevented)throw new Error("body callback cancellation");
      Reflect.apply(callback,{},[event]);body.ongamepadconnected=null;
      Reflect.apply(callback,body,[event]);
      return body.ongamepadconnected===null;
    })()"#,
    );
    scope.perform_microtask_checkpoint();
    branch_coverage::save(scope);
    reset();
}

#[test]
fn platform_install_preserves_host_text_decoder() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::run_js_checked(
        scope,
        "globalThis.hostDecoder = class TextDecoder {}; globalThis.TextDecoder = hostDecoder;",
    );
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body>");
    assert_script(scope, "TextDecoder === hostDecoder");
    let global = context.global(scope);
    bind_method(scope, global, "__urlNative", native_url_dispatch);
    crate::browser_env::run_js_checked(scope, include_str!("platform_globals.js"));
    assert_script(scope, "TextDecoder === hostDecoder");
    branch_coverage::save(scope);
    reset();
}

#[test]
fn platform_install_keeps_accessor_and_inherited_decoder_providers() {
    tests::init_v8();
    let isolate = &mut tests::plain_isolate();
    for setup in [
        "globalThis.hostDecoder=class TextDecoder {};globalThis.reads=0;Object.defineProperty(globalThis,'TextDecoder',{configurable:false,get(){reads++;return hostDecoder}});",
        "globalThis.hostDecoder=class TextDecoder {};globalThis.reads=0;Object.defineProperty(Object.getPrototypeOf(globalThis),'TextDecoder',{configurable:true,get(){reads++;return hostDecoder}});",
        "globalThis.hostDecoder=class TextDecoder {};Object.defineProperty(Object.getPrototypeOf(globalThis),'TextDecoder',{configurable:true,value:hostDecoder});",
    ] {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::run_js_checked(scope, setup);
        crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body>");
        assert_script(scope, "TextDecoder===hostDecoder");
        reset();
    }
}
