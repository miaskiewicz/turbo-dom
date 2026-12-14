use super::*;
use sha2::{Digest, Sha256};

fn matches_chrome(probe: &str, control: &str) {
    matches_chrome_with_host(probe, control, "");
}

fn matches_chrome_with_host(probe: &str, control: &str, setup: &str) {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html(scope, "<!doctype html><body></body>");
    if !setup.is_empty() {
        run_engine_script(scope, setup).unwrap();
    }
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(scope, probe).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| {
            panic!(
                "{}",
                crate::browser_env::crate_surface::harness_tests::thrown(scope.exception(), scope)
            )
        });
    let actual: serde_json::Value =
        serde_json::from_str(&result.to_rust_string_lossy(scope)).unwrap();
    let control: serde_json::Value = serde_json::from_str(control).unwrap();
    assert_eq!(control["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        control["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        control["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    assert_eq!(control["realmsVerified"].as_array().unwrap().len(), 3);
    assert_eq!(actual, control["result"]);
    branch_coverage::save(scope);
    reset();
}

#[test]
fn reflected_physical_lengths_match_chrome158() {
    matches_chrome(
        include_str!("svg_length_probe.js"),
        include_str!("svg_length_chrome158.json"),
    );
}

#[test]
fn animated_length_brands_adoption_and_poison_match_chrome158() {
    matches_chrome(
        include_str!("svg_length_edges_probe.js"),
        include_str!("svg_length_edges_chrome158.json"),
    );
}

#[test]
fn invalid_relative_and_readonly_lengths_match_chrome158() {
    matches_chrome(
        include_str!("svg_length_extra_probe.js"),
        include_str!("svg_length_extra_chrome158.json"),
    );
}

#[test]
fn borrowed_cross_realm_length_members_match_chrome158() {
    matches_chrome(
        include_str!("svg_length_realms_probe.js"),
        include_str!("svg_length_realms_chrome158.json"),
    );
}

#[test]
fn private_creation_factory_keeps_identity_and_fails_closed_when_missing() {
    tests::init_v8();
    crate_surface::EXPOSE_TEST_NAMESPACE.with(|flag| flag.set(true));
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html(scope, "<!doctype html><body></body>");
    let code = r#"(() => {
      const factory = __testNs.svgLengthFactory;
      const first = document.createElementNS('http://www.w3.org/2000/svg', 'rect');
      if (factory(first, 'width') !== factory(first, 'width')) throw new Error('factory identity');
      const descriptor = Object.getOwnPropertyDescriptor(__testNs, 'svgLengthFactory');
      delete __testNs.svgLengthFactory;
      let error;
      try { document.createElementNS('http://www.w3.org/2000/svg', 'rect').width; }
      catch (e) { error = e.name; }
      finally { Object.defineProperty(__testNs, 'svgLengthFactory', descriptor); }
      return error === 'TypeError';
    })()"#;
    let source = v8::String::new(scope, code).unwrap();
    assert!(v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .is_true());
    branch_coverage::save(scope);
    reset();
}

#[test]
fn svg_length_grammar_matches_chrome158() {
    matches_chrome(
        include_str!("svg_length_grammar_probe.js"),
        include_str!("svg_length_grammar_chrome158.json"),
    );
}

#[test]
fn viewport_and_font_relative_lengths_match_chrome158_with_host_basis() {
    // The host provides used geometry; this fixture returns the exact dimensions
    // measured in the independent Chrome control, including its nested viewBox.
    let host = r#"__tsNs.layoutUsedSize = () => [200,100,200,100,20];
      __tsNs.svgViewportBasis = __tsNs.svgViewportBasis || ((element, axis) => {
        let root = element.parentElement;
        while (root && root.localName !== 'svg') root = root.parentElement;
        if (!root) return null;
        const box = root.getAttribute('viewBox');
        const numbers = box ? box.split(' ').map(Number) : [0,0,200,100];
        const w=numbers[2], h=numbers[3];
        return axis==='x' ? w : axis==='y' ? h : Math.sqrt((w*w+h*h)/2);
      });"#;
    matches_chrome_with_host(
        include_str!("svg_length_relative_probe.js"),
        include_str!("svg_length_relative_chrome158.json"),
        host,
    );
}

#[test]
fn relative_lengths_track_display_state_with_host_basis() {
    let host = r#"__tsNs.layoutUsedSize = () => null;
      __tsNs.svgViewportBasis = (_,axis) => axis==='x' ? 400 : 80;"#;
    matches_chrome_with_host(
        include_str!("svg_length_display_probe.js"),
        include_str!("svg_length_display_chrome158.json"),
        host,
    );
}

#[test]
fn relative_lengths_use_the_current_document_host_across_adoption() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html(scope, "<!doctype html><body></body>");
    run_engine_script(
        scope,
        "__tsNs.svgViewportBasis=()=>400; __tsNs.layoutUsedSize=()=>[1,1,1,1,20];",
    )
    .unwrap();
    crate_surface::EXPOSE_TEST_NAMESPACE.with(|flag| flag.set(true));
    let code = r#"(() => {
      const frame=document.createElement('iframe'); document.body.append(frame);
      const w=frame.contentWindow;
      w.__testNs.svgViewportBasis=()=>200; w.__testNs.layoutUsedSize=()=>[1,1,1,1,30];
      const svg=w.document.createElementNS('http://www.w3.org/2000/svg','svg');
      const rect=w.document.createElementNS('http://www.w3.org/2000/svg','rect');
      rect.setAttribute('width','25%'); rect.setAttribute('x','2em'); svg.append(rect); w.document.body.append(svg);
      const width=Object.getOwnPropertyDescriptor(SVGRectElement.prototype,'width').get.call(rect).baseVal;
      const x=rect.x.baseVal;
      const before=[width.value,x.value];
      document.adoptNode(svg); document.body.append(svg);
      const after=[width.value,x.value]; frame.remove();
      return JSON.stringify([before,after,width===rect.width.baseVal]);
    })()"#;
    let source = v8::String::new(scope, code).unwrap();
    let value = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    assert_eq!(value.to_rust_string_lossy(scope), "[[50,60],[100,40],true]");
    branch_coverage::save(scope);
    reset();
}

#[test]
fn unavailable_relative_bases_fail_closed() {
    tests::init_v8();
    crate_surface::EXPOSE_TEST_NAMESPACE.with(|flag| flag.set(true));
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html(scope, "<!doctype html><body></body>");
    let code = r#"(() => {
      const a=fn=>{try {fn();return 'no error'} catch(e){return e.name}};
      const root=document.createElementNS('http://www.w3.org/2000/svg','svg');
      const r=document.createElementNS(root.namespaceURI,'rect');root.append(r);document.body.append(root);
      r.setAttribute('width','25%');const width=r.width.baseVal; const out=[];
      delete __testNs.svgViewportBasis;out.push(a(()=>width.value));
      __testNs.svgViewportBasis=()=>NaN;out.push(a(()=>width.value));
      __testNs.svgViewportBasis=()=>-1;out.push(a(()=>width.value));
      __testNs.svgViewportBasis=()=>0;out.push(width.value,a(()=>{width.value=1}));
      r.setAttribute('width','1px');out.push(a(()=>width.convertToSpecifiedUnits(2)));
      r.setAttribute('x','1em');const x=r.x.baseVal;
      delete __testNs.layoutUsedSize;out.push(a(()=>x.value));
      __testNs.layoutUsedSize=()=>null;out.push(a(()=>x.value));
      __testNs.layoutUsedSize=()=>[0,0,0,0,NaN];out.push(a(()=>x.value));
      __testNs.layoutUsedSize=()=>{throw Error('host')};out.push(a(()=>x.value));
      r.setAttribute('x','1ex');out.push(a(()=>x.value));
      r.setAttribute('x','1em');const desc=Object.getOwnPropertyDescriptor(__testNs,'svgLengthFactory');
      delete __testNs.svgLengthFactory;out.push(a(()=>x.value));Object.defineProperty(__testNs,'svgLengthFactory',desc);
      return JSON.stringify(out);
    })()"#;
    let source = v8::String::new(scope, code).unwrap();
    let value = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    assert_eq!(
        value.to_rust_string_lossy(scope),
        r#"["NotSupportedError","NotSupportedError","NotSupportedError",0,"no error","no error","NotSupportedError","NotSupportedError","NotSupportedError","NotSupportedError","NotSupportedError","NotSupportedError"]"#
    );
    branch_coverage::save(scope);
    reset();
}

#[test]
fn zero_viewport_length_conversions_match_chrome158() {
    matches_chrome_with_host(
        include_str!("svg_length_zero_basis_probe.js"),
        include_str!("svg_length_zero_basis_chrome158.json"),
        "__tsNs.layoutUsedSize=()=>null; __tsNs.svgViewportBasis=()=>400;",
    );
}

#[test]
fn use_and_image_length_reflections_match_chrome158() {
    matches_chrome(
        include_str!("svg_length_use_image_probe.js"),
        include_str!("svg_length_use_image_chrome158.json"),
    );
}

#[test]
fn relative_length_queries_ignore_poisoned_page_apis() {
    matches_chrome_with_host(
        include_str!("svg_length_relative_poison_probe.js"),
        include_str!("svg_length_relative_poison_chrome158.json"),
        "__tsNs.layoutUsedSize=()=>[200,100,200,100,20]; __tsNs.svgViewportBasis=()=>400;",
    );
}

#[test]
fn circle_and_ellipse_cy_percent_match_chrome158() {
    matches_chrome_with_host(
        include_str!("svg_length_cy_probe.js"),
        include_str!("svg_length_cy_chrome158.json"),
        "__tsNs.svgViewportBasis=(_,axis)=>axis==='y'?100:400;",
    );
}

#[test]
fn relative_length_deep_style_context_fails_closed() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html(scope, "<!doctype html><body></body>");
    run_engine_script(scope, "__tsNs.svgViewportBasis=()=>100;").unwrap();
    let code = r#"(() => {
      const ns='http://www.w3.org/2000/svg', root=document.createElementNS(ns,'svg');
      document.body.append(root); let node=root;
      for(let i=0;i<520;i++){const child=document.createElementNS(ns,'g');node.append(child);node=child;}
      const circle=document.createElementNS(ns,'circle');circle.setAttribute('cy','50%');node.append(circle);
      try { return String(circle.cy.baseVal.value); } catch(error) { return error.name; }
    })()"#;
    let source = v8::String::new(scope, code).unwrap();
    let value = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    assert_eq!(value.to_rust_string_lossy(scope), "NotSupportedError");
    branch_coverage::save(scope);
    reset();
}

#[test]
fn gradient_marker_mask_and_pattern_lengths_match_chrome158() {
    matches_chrome_with_host(
        include_str!("svg_length_paint_probe.js"),
        include_str!("svg_length_paint_chrome158.json"),
        "__tsNs.svgViewportBasis=(_,axis)=>axis==='y'?100:axis==='r'?Math.sqrt((400*400+100*100)/2):400;",
    );
}

fn smil_matches_chrome(probe: &str, fixture: &str) {
    let control: serde_json::Value = serde_json::from_str(fixture).unwrap();
    assert_eq!(control["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        control["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        control["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html(scope, "<!doctype html><body></body>");
    let source = format!("JSON.stringify({})", probe.trim().trim_end_matches(';'));
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(scope, &source).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| {
            panic!(
                "SMIL probe failed: {}",
                crate::browser_env::crate_surface::harness_tests::thrown(scope.exception(), scope)
            )
        });
    let actual: serde_json::Value =
        serde_json::from_str(&result.to_rust_string_lossy(scope)).unwrap();
    assert_eq!(actual, control["result"]);
    branch_coverage::save(scope);
    reset();
}

#[test]
fn paused_smil_numeric_geometry_matches_chrome158() {
    smil_matches_chrome(
        include_str!("svg_smil_seek_probe.js"),
        include_str!("svg_smil_seek_chrome158.json"),
    );
}

#[test]
fn paused_smil_foreign_realm_and_adoption_match_chrome158() {
    smil_matches_chrome(
        include_str!("svg_smil_realms_probe.js"),
        include_str!("svg_smil_realms_chrome158.json"),
    );
}

#[test]
fn paused_smil_lifecycle_matches_chrome158() {
    smil_matches_chrome(
        include_str!("svg_smil_lifecycle_probe.js"),
        include_str!("svg_smil_lifecycle_chrome158.json"),
    );
}

#[test]
fn paused_smil_removals_survive_observer_delivery_and_detached_edits() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html(scope, "<!doctype html><body></body>");
    run_engine_script(scope, r#"(() => {
      const n='http://www.w3.org/2000/svg';
      globalThis.root=document.createElementNS(n,'svg');
      globalThis.group=document.createElementNS(n,'g');
      globalThis.rect=document.createElementNS(n,'rect');
      const a=document.createElementNS(n,'animate');
      rect.setAttribute('x','5');a.setAttribute('attributeName','x');
      a.setAttribute('from','10');a.setAttribute('to','110');a.setAttribute('dur','2s');
      rect.appendChild(a);group.appendChild(rect);root.appendChild(group);document.body.appendChild(root);
      root.pauseAnimations();root.setCurrentTime(1);
      if(rect.x.animVal.value!==60) throw Error('seek');
      group.remove();rect.remove();root.appendChild(rect);
    })()"#).unwrap();
    scope.perform_microtask_checkpoint();
    let source = v8::String::new(
        scope,
        "rect.x.animVal.value === 5 && rect.getBBox().x === 5",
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
fn paused_smil_repeat_and_begin_match_chrome158() {
    smil_matches_chrome(
        include_str!("svg_smil_repeat_probe.js"),
        include_str!("svg_smil_repeat_chrome158.json"),
    );
}

#[test]
fn paused_smil_repeat_duration_overflow_fails_closed() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html(scope, "<!doctype html><body></body>");
    let code = r#"(() => {
      const n='http://www.w3.org/2000/svg', root=document.createElementNS(n,'svg');
      const rect=document.createElementNS(n,'rect'), anim=document.createElementNS(n,'animate');
      rect.setAttribute('x','5');anim.setAttribute('attributeName','x');
      anim.setAttribute('from','10');anim.setAttribute('to','110');anim.setAttribute('dur','2s');
      anim.setAttribute('repeatCount','indefinite');anim.setAttribute('repeatDur','9'.repeat(400)+'s');
      rect.appendChild(anim);root.appendChild(rect);document.body.appendChild(root);
      root.pauseAnimations();root.setCurrentTime(1);return rect.x.animVal.value===5;
    })()"#;
    let source = v8::String::new(scope, code).unwrap();
    assert!(v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .is_true());
    branch_coverage::save(scope);
    reset();
}
