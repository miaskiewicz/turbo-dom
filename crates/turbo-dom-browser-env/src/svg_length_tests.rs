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
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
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
    let isolate = &mut tests::plain_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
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
    let isolate = &mut tests::plain_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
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
    let isolate = &mut tests::plain_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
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
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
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
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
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
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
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
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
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

#[test]
fn smil_live_clock_advances_and_pauses_with_trusted_frame_host() {
    let probe = include_str!("svg_smil_live_probe.js");
    let control: serde_json::Value =
        serde_json::from_str(include_str!("svg_smil_live_chrome158.json")).unwrap();
    assert_eq!(control["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        control["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        control["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    for key in [
        "unattached",
        "advanced",
        "paused",
        "sought",
        "resumed",
        "detached",
        "reattached",
        "reactivated",
    ] {
        assert_eq!(control["result"][key], true);
    }
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    run_engine_script(scope, r#"(() => {
      let now=0, pending=null;
      __tsNs.installAnimationHost({now:()=>now,frame:handler=>{pending=handler;},task:()=>{}});
      globalThis.step=()=>{now+=100;const frame=pending;pending=null;if(frame){frame.update();frame.dispatch();frame.commit();}};
      const n='http://www.w3.org/2000/svg';globalThis.root=document.createElementNS(n,'svg');
      globalThis.rect=document.createElementNS(n,'rect');const a=document.createElementNS(n,'animate');
      rect.setAttribute('x','5');a.setAttribute('attributeName','x');a.setAttribute('from','10');a.setAttribute('to','110');a.setAttribute('dur','2s');
      rect.appendChild(a);root.appendChild(rect);document.body.appendChild(root);
    })()"#).unwrap();
    scope.perform_microtask_checkpoint();
    let code = r#"(() => {
      const initial=root.getCurrentTime();step();step();const first=root.getCurrentTime(),value=rect.x.animVal.value;
      root.pauseAnimations();step();const paused=root.getCurrentTime();root.unpauseAnimations();step();const resumed=root.getCurrentTime();
      root.remove();step();const detached=root.getCurrentTime();document.body.appendChild(root);const reattached=rect.x.animVal.value;step();const active=rect.x.animVal.value;
      root.setCurrentTime(1);const sought=root.getCurrentTime();step();const after=root.getCurrentTime();
      return initial===0 && first>0 && value>10 && first===paused && resumed>paused && detached>resumed && reattached===5 && active>10 && sought===1 && after>1;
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
fn static_svg_does_not_keep_requesting_frames() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    run_engine_script(scope, r#"(() => {
      let pending=null; __tsNs.installAnimationHost({now:()=>100,frame:h=>{pending=h;},task:()=>{}});
      globalThis.runFrame=()=>{const f=pending;pending=null;if(f){f.update();f.dispatch();f.commit();}};
      globalThis.hasFrame=()=>pending!==null;
      document.body.appendChild(document.createElementNS('http://www.w3.org/2000/svg','svg'));
    })()"#).unwrap();
    scope.perform_microtask_checkpoint();
    let source = v8::String::new(scope, "hasFrame() && (runFrame(), !hasFrame())").unwrap();
    assert!(v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .is_true());
    branch_coverage::save(scope);
    reset();
}

#[test]
fn imperative_connected_shadow_smil_matches_chrome_frame_contract() {
    let probe = include_str!("svg_smil_live_probe.js");
    let control: serde_json::Value =
        serde_json::from_str(include_str!("svg_smil_live_chrome158.json")).unwrap();
    assert_eq!(
        control["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    assert_eq!(
        control["result"]["shadowModes"],
        serde_json::json!([true, true])
    );
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope,isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    run_engine_script(scope,r#"(() => {
      let now=0,pending=null;__tsNs.installAnimationHost({now:()=>now,frame:h=>{pending=h;},task:()=>{}});
      globalThis.step=()=>{now+=100;const f=pending;pending=null;if(f){f.update();f.dispatch();f.commit();}};
      globalThis.hosts=[];globalThis.roots=[];globalThis.rects=[];const n='http://www.w3.org/2000/svg';
      for(const mode of ['open','closed']) {const host=document.createElement('div');document.body.appendChild(host);const shadow=host.attachShadow({mode});
        const root=document.createElementNS(n,'svg'),rect=document.createElementNS(n,'rect'),a=document.createElementNS(n,'animate');rect.setAttribute('x','5');
        for(const [k,v] of Object.entries({attributeName:'x',from:'10',to:'110',dur:'20s',fill:'freeze'}))a.setAttribute(k,v);
        rect.appendChild(a);root.appendChild(rect);shadow.appendChild(root);hosts.push(host);roots.push(root);rects.push(rect);}
    })()"#).unwrap();
    scope.perform_microtask_checkpoint();
    let code="step();step();const advanced=roots.every((r,i)=>r.getCurrentTime()>0 && rects[i].x.animVal.value>10);for(const h of hosts){h.remove();document.body.appendChild(h);}const reattached=rects.every(r=>r.x.animVal.value===5);step();advanced && reattached && rects.every(r=>r.x.animVal.value>10)";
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
fn live_smil_frame_budget_is_shared_and_rotates_between_roots() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    run_engine_script(scope, r#"(() => {
      let now=0,pending=null;__tsNs.installAnimationHost({now:()=>now,frame:h=>{pending=h;},task:()=>{}});
      globalThis.step=()=>{now+=100;const f=pending;pending=null;if(f){f.update();f.dispatch();f.commit();}};
      globalThis.roots=[];globalThis.rects=[];const n='http://www.w3.org/2000/svg';
      for(let i=0;i<2;i++) {const root=document.createElementNS(n,'svg');
        root.innerHTML='<g></g>'.repeat(4100)+'<rect x="5"><animate attributeName="x" from="10" to="110" dur="2s"/></rect>';
        roots.push(root);rects.push(root.lastElementChild);document.body.appendChild(root);
      }
      globalThis.read=i=>{try{return rects[i].x.animVal.value;}catch(e){return e.name;}};
    })()"#).unwrap();
    scope.perform_microtask_checkpoint();
    let code = "step();const first=[read(0),read(1)];step();const second=[read(0),read(1)];JSON.stringify([first,second])";
    let source = v8::String::new(scope, code).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    let actual: serde_json::Value =
        serde_json::from_str(&result.to_rust_string_lossy(scope)).unwrap();
    assert!(
        actual[0][0].is_number() && actual[0][1] == "NotSupportedError",
        "{actual}"
    );
    assert!(
        actual[1][0] == "NotSupportedError" && actual[1][1].is_number(),
        "{actual}"
    );
    branch_coverage::save(scope);
    reset();
}

#[test]
fn live_smil_insertion_scan_budget_is_shared_across_fragment_children() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    let code = r#"(() => {
      const n='http://www.w3.org/2000/svg',fragment=document.createDocumentFragment(),roots=[];
      for(let i=0;i<257;i++){const root=document.createElementNS(n,'svg');roots.push(root);fragment.appendChild(root);}
      document.body.appendChild(fragment);
      try { roots[256].getCurrentTime(); return false; } catch(e) { return e.name==='NotSupportedError'; }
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
fn live_smil_unscanned_animation_fails_closed_until_next_frame() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    run_engine_script(scope, r#"(() => {
      let now=0,pending=null;__tsNs.installAnimationHost({now:()=>now,frame:h=>{pending=h;},task:()=>{}});
      globalThis.step=()=>{now+=100;const f=pending;pending=null;if(f){f.update();f.dispatch();f.commit();}};
      const n='http://www.w3.org/2000/svg';globalThis.root=document.createElementNS(n,'svg');
      globalThis.rect=document.createElementNS(n,'rect');rect.setAttribute('x','5');root.appendChild(rect);document.body.appendChild(root);
    })()"#).unwrap();
    scope.perform_microtask_checkpoint();
    run_engine_script(scope, r#"(() => {
      step();const n='http://www.w3.org/2000/svg',f=document.createDocumentFragment();
      for(let i=0;i<256;i++)f.appendChild(document.createTextNode('x'));
      const a=document.createElementNS(n,'animate');a.setAttribute('attributeName','x');a.setAttribute('from','10');a.setAttribute('to','110');a.setAttribute('dur','2s');f.appendChild(a);rect.appendChild(f);
      try{rect.x.animVal.value;throw Error('missing budget error');}catch(e){if(e.name!=='NotSupportedError')throw e;}
    })()"#).unwrap();
    scope.perform_microtask_checkpoint();
    let code = "(step(), rect.x.animVal.value >= 10)";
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
fn smil_registration_does_not_call_host_during_dom_mutation() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    run_engine_script(scope, r#"(() => {
      let mutating=true;globalThis.reentered=false;
      __tsNs.installAnimationHost({now:()=>{if(mutating)reentered=true;return 0;},frame:()=>{if(mutating)reentered=true;},task:()=>{}});
      document.body.appendChild(document.createElementNS('http://www.w3.org/2000/svg','svg'));mutating=false;
    })()"#).unwrap();
    scope.perform_microtask_checkpoint();
    let source = v8::String::new(scope, "!reentered").unwrap();
    assert!(v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .is_true());
    branch_coverage::save(scope);
    reset();
}

#[test]
fn smil_removed_node_overflow_invalidates_until_explicit_rescan() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    let code = r#"(() => {
      const n='http://www.w3.org/2000/svg',root=document.createElementNS(n,'svg'),rect=document.createElementNS(n,'rect'),group=document.createElementNS(n,'g'),anim=document.createElementNS(n,'animate');
      rect.setAttribute('x','5');anim.setAttribute('attributeName','x');anim.setAttribute('from','10');anim.setAttribute('to','110');anim.setAttribute('dur','2s');rect.appendChild(anim);
      group.innerHTML='<g></g>'.repeat(257);root.appendChild(rect);root.appendChild(group);document.body.appendChild(root);root.pauseAnimations();root.setCurrentTime(1);
      if(rect.x.animVal.value!==60) return false;group.replaceChildren();let rejected=false;try{rect.x.animVal.value;}catch(e){rejected=e.name==='NotSupportedError';}
      root.setCurrentTime(1);return rejected && rect.x.animVal.value===60;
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
fn finished_live_smil_stops_frames_and_timing_change_restarts_it() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    run_engine_script(scope, r#"(() => {
      let now=0,pending=null;__tsNs.installAnimationHost({now:()=>now,frame:h=>{pending=h;},task:()=>{}});
      globalThis.step=()=>{now+=100;const f=pending;pending=null;if(f){f.update();f.dispatch();f.commit();}};
      globalThis.hasFrame=()=>pending!==null;
      const n='http://www.w3.org/2000/svg';globalThis.root=document.createElementNS(n,'svg');const rect=document.createElementNS(n,'rect');globalThis.anim=document.createElementNS(n,'animate');
      anim.setAttribute('attributeName','x');anim.setAttribute('from','10');anim.setAttribute('to','110');anim.setAttribute('dur','2s');anim.setAttribute('fill','freeze');rect.appendChild(anim);root.appendChild(rect);document.body.appendChild(root);
    })()"#).unwrap();
    scope.perform_microtask_checkpoint();
    run_engine_script(scope,"root.setCurrentTime(3);step();if(hasFrame())throw Error('finished animation kept scheduling');anim.setAttribute('dur','4s');").unwrap();
    scope.perform_microtask_checkpoint();
    let source = v8::String::new(scope, "hasFrame() && (step(),hasFrame())").unwrap();
    assert!(v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .is_true());
    branch_coverage::save(scope);
    reset();
}

#[test]
fn frame_budget_deferral_keeps_unseen_animation_eligible_for_rescan() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    run_engine_script(scope, r#"(() => {
      let now=0,pending=null;__tsNs.installAnimationHost({now:()=>now,frame:h=>{pending=h;},task:()=>{}});
      globalThis.step=()=>{now+=100;const f=pending;pending=null;if(f){f.update();f.dispatch();f.commit();}};globalThis.hasFrame=()=>pending!==null;
      const n='http://www.w3.org/2000/svg',first=document.createElementNS(n,'svg'),second=document.createElementNS(n,'svg');
      first.innerHTML='<g></g>'.repeat(4100);
      second.innerHTML='<rect x="5"><animate attributeName="x" from="10" to="110" dur="2s"/></rect>'+'<g></g>'.repeat(4100);
      globalThis.rect=second.firstElementChild;document.body.appendChild(first);document.body.appendChild(second);
    })()"#).unwrap();
    scope.perform_microtask_checkpoint();
    let code="step();const again=hasFrame();let blocked=false;try{rect.x.animVal.value;}catch(e){blocked=e.name==='NotSupportedError';}step();again && blocked && rect.x.animVal.value>=10";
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
fn invalid_smil_host_clock_stops_frame_requests() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    run_engine_script(scope, r#"(() => {
      let pending=null;__tsNs.installAnimationHost({now:()=>NaN,frame:h=>{pending=h;},task:()=>{}});
      globalThis.step=()=>{const f=pending;pending=null;if(f){f.update();f.dispatch();f.commit();}};globalThis.hasFrame=()=>pending!==null;
      const n='http://www.w3.org/2000/svg';globalThis.root=document.createElementNS(n,'svg');const rect=document.createElementNS(n,'rect'),anim=document.createElementNS(n,'animate');
      anim.setAttribute('attributeName','x');anim.setAttribute('from','10');anim.setAttribute('to','110');anim.setAttribute('dur','2s');rect.appendChild(anim);root.appendChild(rect);document.body.appendChild(root);
    })()"#).unwrap();
    scope.perform_microtask_checkpoint();
    let code="step();let blocked=false;try{root.getCurrentTime();}catch(e){blocked=e.name==='NotSupportedError';}blocked && !hasFrame()";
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
fn detached_finite_smil_stops_and_rescans_when_reattached() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    run_engine_script(scope, r#"(() => {
      let now=0,pending=null;__tsNs.installAnimationHost({now:()=>now,frame:h=>{pending=h;},task:()=>{}});
      globalThis.step=()=>{now+=100;const f=pending;pending=null;if(f){f.update();f.dispatch();f.commit();}};globalThis.hasFrame=()=>pending!==null;
      const n='http://www.w3.org/2000/svg';globalThis.root=document.createElementNS(n,'svg');globalThis.rect=document.createElementNS(n,'rect');const a=document.createElementNS(n,'animate');
      rect.setAttribute('x','5');a.setAttribute('attributeName','x');a.setAttribute('from','10');a.setAttribute('to','110');a.setAttribute('dur','0.1s');a.setAttribute('fill','freeze');rect.appendChild(a);root.appendChild(rect);document.body.appendChild(root);root.remove();
    })()"#).unwrap();
    scope.perform_microtask_checkpoint();
    run_engine_script(scope,"step();step();if(hasFrame())throw Error('detached animation kept scheduling');document.body.appendChild(root);").unwrap();
    scope.perform_microtask_checkpoint();
    let source = v8::String::new(
        scope,
        "hasFrame() && (step(),rect.x.animVal.value===110) && !hasFrame()",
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
fn wide_smil_subtree_overflow_schedules_affected_root_rescan() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    run_engine_script(scope, r#"(() => {
      let now=0,pending=null;__tsNs.installAnimationHost({now:()=>now,frame:h=>{pending=h;},task:()=>{}});
      globalThis.step=()=>{now+=100;const f=pending;pending=null;if(f){f.update();f.dispatch();f.commit();}};
      const n='http://www.w3.org/2000/svg';globalThis.root=document.createElementNS(n,'svg');globalThis.rect=document.createElementNS(n,'rect');rect.setAttribute('x','5');root.appendChild(rect);document.body.appendChild(root);
    })()"#).unwrap();
    scope.perform_microtask_checkpoint();
    run_engine_script(scope, r#"(() => {
      step();const n='http://www.w3.org/2000/svg',wide=document.createElementNS(n,'g');
      wide.innerHTML='<g></g>'.repeat(257)+'<rect x="5"><animate attributeName="x" from="10" to="110" dur="2s"/></rect>';
      globalThis.target=wide.lastElementChild;root.appendChild(wide);
      try{target.x.animVal.value;throw Error('missing budget error');}catch(e){if(e.name!=='NotSupportedError')throw e;}
    })()"#).unwrap();
    scope.perform_microtask_checkpoint();
    let source = v8::String::new(scope, "(step(),target.x.animVal.value>=10)").unwrap();
    assert!(v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .is_true());
    branch_coverage::save(scope);
    reset();
}

#[test]
fn discarded_paused_svg_roots_do_not_exhaust_live_clock_capacity() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    run_engine_script(scope, r#"(() => {
      const n='http://www.w3.org/2000/svg';
      for(let i=0;i<1024;i++){const root=document.createElementNS(n,'svg');document.body.appendChild(root);root.pauseAnimations();root.remove();}
    })()"#).unwrap();
    scope.perform_microtask_checkpoint();
    scope.low_memory_notification();
    scope.perform_microtask_checkpoint();
    scope.low_memory_notification();
    let code="(()=>{const root=document.createElementNS('http://www.w3.org/2000/svg','svg');document.body.appendChild(root);return root.getCurrentTime()===0;})()";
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
fn finished_live_smil_end_time_stops_and_extension_restarts_frames() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    run_engine_script(scope, r#"(() => {
      let now=0,pending=null;__tsNs.installAnimationHost({now:()=>now,frame:h=>{pending=h;},task:()=>{}});
      globalThis.step=()=>{now+=100;const f=pending;pending=null;if(f){f.update();f.dispatch();f.commit();}};globalThis.hasFrame=()=>pending!==null;
      const n='http://www.w3.org/2000/svg';globalThis.root=document.createElementNS(n,'svg');const rect=document.createElementNS(n,'rect');globalThis.anim=document.createElementNS(n,'animate');
      anim.setAttribute('attributeName','x');anim.setAttribute('from','10');anim.setAttribute('to','110');anim.setAttribute('dur','2s');anim.setAttribute('end','1s');anim.setAttribute('fill','freeze');rect.appendChild(anim);root.appendChild(rect);document.body.appendChild(root);
    })()"#).unwrap();
    scope.perform_microtask_checkpoint();
    run_engine_script(scope,"root.setCurrentTime(1);step();if(hasFrame())throw Error('finished animation kept scheduling');anim.setAttribute('end','3s');").unwrap();
    scope.perform_microtask_checkpoint();
    let source = v8::String::new(scope, "hasFrame() && (step(),hasFrame())").unwrap();
    assert!(v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .is_true());
    branch_coverage::save(scope);
    reset();
}

#[test]
fn light_smil_live_contract_survives_snapshot_rehydration() {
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
    smil_live_clock_advances_and_pauses_with_trusted_frame_host();
}

#[test]
fn snapshot_smil_observers_restore_across_contexts_without_duplicates() {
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
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope,isolate);
    let first = v8::Context::new(scope, Default::default());
    let first = v8::Global::new(scope, first);
    let second = v8::Context::new(scope, Default::default());
    let second = v8::Global::new(scope, second);
    let setup = r#"(() => {const n='http://www.w3.org/2000/svg';globalThis.root=document.createElementNS(n,'svg');globalThis.rect=document.createElementNS(n,'rect');const a=document.createElementNS(n,'animate');rect.setAttribute('x','5');a.setAttribute('attributeName','x');a.setAttribute('from','10');a.setAttribute('to','110');a.setAttribute('dur','2s');rect.appendChild(a);root.appendChild(rect);document.body.appendChild(root);root.pauseAnimations();root.setCurrentTime(1);})()"#;
    for context in [&first, &second] {
        let context = v8::Local::new(scope, context);
        let scope = &mut v8::ContextScope::new(scope, context);
        v8::scope!(let scope, scope);
        crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
        run_engine_script(scope, setup).unwrap();
    }
    {
        let context = v8::Local::new(scope, &first);
        let scope = &mut v8::ContextScope::new(scope, context);
        v8::scope!(let scope, scope);
        assert_eq!(mutation_observers::live_observer_count(scope), 2);
    }
    for (index, context) in [&first, &second].into_iter().enumerate() {
        let context = v8::Local::new(scope, context);
        let scope = &mut v8::ContextScope::new(scope, context);
        v8::scope!(let scope, scope);
        let value = run_engine_script(
            scope,
            "rect.remove();root.appendChild(rect);return rect.x.animVal.value",
        )
        .unwrap();
        let text = value.to_rust_string_lossy(scope);
        assert_eq!(text, "5", "context {index}");
    }
    {
        let context = v8::Local::new(scope, &first);
        let scope = &mut v8::ContextScope::new(scope, context);
        v8::scope!(let scope, scope);
        run_engine_script(
            scope,
            "document.open();document.write('<!doctype html><body></body>');document.close();",
        )
        .unwrap();
        run_engine_script(scope, setup).unwrap();
        let value = run_engine_script(
            scope,
            "rect.remove();root.appendChild(rect);return rect.x.animVal.value===5",
        )
        .unwrap();
        assert!(value.is_true());
    }
    scope.perform_microtask_checkpoint();
    scope.low_memory_notification();
    scope.perform_microtask_checkpoint();
    scope.low_memory_notification();
    {
        let context = v8::Local::new(scope, &first);
        let scope = &mut v8::ContextScope::new(scope, context);
        v8::scope!(let scope, scope);
        assert_eq!(mutation_observers::live_observer_count(scope), 2);
    }
    reset();
}

#[test]
fn shadow_smil_discovers_detached_host_and_nested_closed_roots() {
    let probe = include_str!("svg_smil_live_probe.js");
    let control: serde_json::Value =
        serde_json::from_str(include_str!("svg_smil_live_chrome158.json")).unwrap();
    assert_eq!(
        control["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    assert_eq!(control["result"]["nestedDetached"], true);
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope,isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    run_engine_script(scope,r#"(() => {
      let now=0,pending=null;__tsNs.installAnimationHost({now:()=>now,frame:h=>{pending=h;},task:()=>{}});
      globalThis.step=()=>{now+=100;const f=pending;pending=null;if(f){f.update();f.dispatch();f.commit();}};
      const n='http://www.w3.org/2000/svg';globalThis.outer=document.createElement('div');const a=outer.attachShadow({mode:'closed'}),inner=document.createElement('div');a.appendChild(inner);const b=inner.attachShadow({mode:'closed'});
      globalThis.svg=document.createElementNS(n,'svg');globalThis.rect=document.createElementNS(n,'rect');const anim=document.createElementNS(n,'animate');rect.setAttribute('x','5');
      for(const [k,v] of Object.entries({attributeName:'x',from:'10',to:'110',dur:'20s',fill:'freeze'}))anim.setAttribute(k,v);
      rect.appendChild(anim);svg.appendChild(rect);b.appendChild(svg);document.body.appendChild(outer);
    })()"#).unwrap();
    scope.perform_microtask_checkpoint();
    let code="step();step();const active=svg.getCurrentTime()>0 && rect.x.animVal.value>10;outer.remove();document.body.appendChild(outer);const reset=rect.x.animVal.value===5;step();active && reset && rect.x.animVal.value>10";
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
fn shadow_smil_observer_limit_fails_closed() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope,isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    let code = r#"(() => {
      const n='http://www.w3.org/2000/svg',started=document.createElementNS(n,'svg'),startedRect=document.createElementNS(n,'rect'),startedAnim=document.createElementNS(n,'animate');
      startedAnim.setAttribute('attributeName','x');startedAnim.setAttribute('from','10');startedAnim.setAttribute('to','110');startedAnim.setAttribute('dur','2s');startedRect.appendChild(startedAnim);started.appendChild(startedRect);document.body.appendChild(started);started.pauseAnimations();started.setCurrentTime(1);if(startedRect.x.animVal.value!==60)return false;
      let host,shadow;for(let i=0;i<1024;i++){host=document.createElement('div');document.body.appendChild(host);shadow=host.attachShadow({mode:'closed'});}
      const root=document.createElementNS(n,'svg'),rect=document.createElementNS(n,'rect'),anim=document.createElementNS(n,'animate');
      anim.setAttribute('attributeName','x');anim.setAttribute('from','10');anim.setAttribute('to','110');anim.setAttribute('dur','2s');rect.appendChild(anim);root.appendChild(rect);shadow.appendChild(root);host.remove();document.body.appendChild(host);
      shadow.appendChild(started);let startedClock=false,startedValue=false;try{started.getCurrentTime();}catch(e){startedClock=e.name==='NotSupportedError';}try{startedRect.x.animVal.value;}catch(e){startedValue=e.name==='NotSupportedError';}
      let clock=false,value=false;try{root.getCurrentTime();}catch(e){clock=e.name==='NotSupportedError';}try{rect.x.animVal.value;}catch(e){value=e.name==='NotSupportedError';}return clock && value && startedClock && startedValue;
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
fn shadow_smil_cross_document_adoption_matches_chrome() {
    let probe = include_str!("svg_smil_live_probe.js");
    let control: serde_json::Value =
        serde_json::from_str(include_str!("svg_smil_live_chrome158.json")).unwrap();
    assert_eq!(
        control["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope,isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    let code = r#"(() => {
      const n='http://www.w3.org/2000/svg',f=document.createElement('iframe');document.body.appendChild(f);const d=f.contentDocument,h=d.createElement('div');d.body.appendChild(h);
      const sh=h.attachShadow({mode:'closed'}),root=d.createElementNS(n,'svg'),rect=d.createElementNS(n,'rect'),anim=d.createElementNS(n,'animate');rect.setAttribute('x','5');
      for(const [k,v] of Object.entries({attributeName:'x',from:'10',to:'110',dur:'2s',fill:'freeze'}))anim.setAttribute(k,v);
      rect.appendChild(anim);root.appendChild(rect);sh.appendChild(root);root.pauseAnimations();root.setCurrentTime(1);const before=[root.getCurrentTime(),rect.x.animVal.value];
      document.adoptNode(h);document.body.appendChild(h);const after=[root.getCurrentTime(),rect.x.animVal.value];root.setCurrentTime(1);return JSON.stringify([before,after,[root.getCurrentTime(),rect.x.animVal.value]]);
    })()"#;
    v8::tc_scope!(let scope,scope);
    let source = v8::String::new(scope, code).unwrap();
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
    assert_eq!(actual, control["result"]["shadowAdoption"]);
    branch_coverage::save(scope);
    reset();
}

#[test]
fn shadow_smil_discovers_connected_declarative_tree() {
    let probe = include_str!("svg_smil_live_probe.js");
    let control: serde_json::Value =
        serde_json::from_str(include_str!("svg_smil_live_chrome158.json")).unwrap();
    assert_eq!(
        control["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    assert_eq!(control["result"]["declarative"], true);
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope,isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    run_engine_script(scope,r#"(() => {
      let now=0,pending=null;__tsNs.installAnimationHost({now:()=>now,frame:h=>{pending=h;},task:()=>{}});
      globalThis.step=()=>{now+=100;const f=pending;pending=null;if(f){f.update();f.dispatch();f.commit();}};
      const container=document.createElement('div');document.body.appendChild(container);
      container.setHTMLUnsafe('<div id="host"><template shadowrootmode="open"><svg><rect x="5"><animate attributeName="x" from="10" to="110" dur="20s"/></rect></svg></template></div>');
      globalThis.svg=container.firstElementChild.shadowRoot.firstElementChild;globalThis.rect=svg.firstElementChild;
    })()"#).unwrap();
    scope.perform_microtask_checkpoint();
    let source = v8::String::new(
        scope,
        "(step(),step(),svg.getCurrentTime()>0 && rect.x.animVal.value>10)",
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
fn shadow_smil_discovers_cloned_shadow_tree() {
    let probe = include_str!("svg_smil_live_probe.js");
    let control: serde_json::Value =
        serde_json::from_str(include_str!("svg_smil_live_chrome158.json")).unwrap();
    assert_eq!(
        control["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    assert_eq!(control["result"]["cloned"], true);
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope,isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    run_engine_script(scope,r#"(() => {
      let now=0,pending=null;__tsNs.installAnimationHost({now:()=>now,frame:h=>{pending=h;},task:()=>{}});
      globalThis.step=()=>{now+=100;const f=pending;pending=null;if(f){f.update();f.dispatch();f.commit();}};
      const n='http://www.w3.org/2000/svg',host=document.createElement('div'),shadow=host.attachShadow({mode:'open',clonable:true}),root=document.createElementNS(n,'svg'),rect=document.createElementNS(n,'rect'),anim=document.createElementNS(n,'animate');
      rect.setAttribute('x','5');for(const [k,v] of Object.entries({attributeName:'x',from:'10',to:'110',dur:'20s'}))anim.setAttribute(k,v);
      rect.appendChild(anim);root.appendChild(rect);shadow.appendChild(root);const clone=host.cloneNode(true);document.body.appendChild(clone);globalThis.svg=clone.shadowRoot.firstElementChild;globalThis.rect=svg.firstElementChild;
    })()"#).unwrap();
    scope.perform_microtask_checkpoint();
    let source = v8::String::new(
        scope,
        "(step(),step(),svg.getCurrentTime()>0 && rect.x.animVal.value>10)",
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
fn shadow_smil_discovers_document_write_declarative_tree() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope,isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    let code = r#"(() => {
      const frame=document.createElement('iframe');document.body.appendChild(frame);const doc=frame.contentDocument;
      doc.open();doc.write('<!doctype html><body><div id="host"><template shadowrootmode="open"><svg><rect x="5"><animate attributeName="x" from="10" to="110" dur="2s"></animate></rect></svg></template></div></body>');doc.close();
      const root=doc.getElementById('host').shadowRoot.firstElementChild,rect=root.firstElementChild;root.pauseAnimations();root.setCurrentTime(1);return rect.x.animVal.value===60;
    })()"#;
    v8::tc_scope!(let scope,scope);
    let source = v8::String::new(scope, code).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| {
            panic!(
                "{}",
                crate::browser_env::crate_surface::harness_tests::thrown(scope.exception(), scope)
            )
        });
    assert!(result.is_true());
    branch_coverage::save(scope);
    reset();
}

#[test]
fn shadow_smil_discovers_initial_declarative_tree() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope,isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope,"<!doctype html><body><div id=host><template shadowrootmode=open><svg><rect x=5><animate attributeName=x from=10 to=110 dur=2s></animate></rect></svg></template></div></body>");
    let code="(()=>{const root=document.getElementById('host').shadowRoot.firstElementChild,rect=root.firstElementChild;root.pauseAnimations();root.setCurrentTime(1);return rect.x.animVal.value===60;})()";
    v8::tc_scope!(let scope,scope);
    let source = v8::String::new(scope, code).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| {
            panic!(
                "{}",
                crate::browser_env::crate_surface::harness_tests::thrown(scope.exception(), scope)
            )
        });
    assert!(result.is_true());
    branch_coverage::save(scope);
    reset();
}

#[test]
fn shadow_smil_imperative_contract_survives_snapshot_rehydration() {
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
    imperative_connected_shadow_smil_matches_chrome_frame_contract();
}

#[test]
fn shadow_smil_initial_declarative_seek_survives_snapshot() {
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
    shadow_smil_discovers_initial_declarative_tree();
}
