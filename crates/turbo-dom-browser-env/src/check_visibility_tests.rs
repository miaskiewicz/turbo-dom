use super::*;
use crate::browser_env::crate_surface::harness_tests::thrown;

#[test]
fn check_visibility_matches_chrome158() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(scope, include_str!("check_visibility_probe.js")).unwrap();
    let value = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    let actual = v8::json::stringify(scope, value)
        .unwrap()
        .to_rust_string_lossy(scope);
    let actual: serde_json::Value = serde_json::from_str(&actual).unwrap();
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("check_visibility_chrome158.json")).unwrap();
    use sha2::Digest;
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("check_visibility_probe.js"))
        ),
        expected["probeSha256"].as_str().unwrap()
    );
    assert_eq!(actual, expected["result"]);
    reset();
}

#[test]
fn check_visibility_uses_intrinsics_and_fresh_options_state() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(
        scope,
        "<!doctype html><body><div id=target></div>",
    );
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(scope, r#"(() => {
      const target=document.getElementById('target'), method=Element.prototype.checkVisibility;
      const before=target.checkVisibility();
      const animation=target.animate([{opacity:1},{opacity:0}],{duration:1000,fill:'both'});
      animation.pause();animation.currentTime=1000;
      if(target.checkVisibility({opacityProperty:true}))throw Error('animated zero opacity');
      animation.currentTime=0;
      if(!target.checkVisibility({opacityProperty:true}))throw Error('fresh animation seek');
      animation.cancel();
      target.style.contentVisibility='auto';
      const descendant=document.createElement('span');target.append(descendant);
      try{descendant.checkVisibility({contentVisibilityAuto:true});throw Error('missing automatic refusal');}catch(error){if(!String(error.message).includes('skipped-content state is unavailable'))throw error;}
      target.style.display='none';
      if(descendant.checkVisibility({contentVisibilityAuto:true}))throw Error('box precedence');
      target.style.display='block';target.style.contentVisibility='visible';descendant.remove();

      CSSStyleDeclaration.prototype.getPropertyValue=function(){throw Error('author CSS method');};
      globalThis.getComputedStyle=function(){throw Error('author computed style');};
      target.getBoundingClientRect=function(){throw Error('author rectangle');};
      if(!target.checkVisibility())throw Error('private intrinsic');
      const result=target.checkVisibility({get opacityProperty(){target.style.display='none';return true;}});
      if(!before||result)throw Error('option mutation');
      let called=false;try{method.call({}, {get checkOpacity(){called=true;return false;}});}catch(error){if(error.name!=='TypeError')throw error;}
      if(called)throw Error('brand order');
      const sentinel=Error('sentinel');try{method.call(target,{get checkOpacity(){throw sentinel;}});throw Error('missing exception');}catch(error){if(error!==sentinel)throw error;}
      target.style.display='block';
      return target.checkVisibility()===true;
    })()"#).unwrap();
    let value = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    assert!(value.is_true());
    reset();
}
