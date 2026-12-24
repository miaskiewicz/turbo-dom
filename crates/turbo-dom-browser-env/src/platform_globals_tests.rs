//! Platform globals (miaskiewicz/turbo-dom gap/platform-globals): URL, URLSearchParams,
//! TextEncoder and TextDecoder as window globals. The committed probe
//! (`platform_globals_probe.js`) exercises every branch — URL parsing of tricky inputs
//! (relative + base, special schemes, percent-encoding, IDNA, file/data URLs), every component
//! setter, the URL ↔ `searchParams` coupling, standalone URLSearchParams
//! (`application/x-www-form-urlencoded` round-trips, sort, iteration, 2-arg has/delete), and the
//! UTF-8 TextEncoder / TextDecoder (multibyte, lone surrogates, encodeInto, BOM, fatal, streaming).
//! The control (`platform_globals_chrome158.json`) is its result in branded Chrome 158.0.8127.108
//! (V8 15.8.62.84), captured on about:blank (`isSecureContext` false) — the binding's default
//! document context.

use super::*;
use crate::browser_env::crate_surface::harness_tests::thrown;

/// The whole surface the probe captures agrees with Chrome 158, section by section and field for
/// field.
#[test]
fn platform_globals_matches_chrome158() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(scope, include_str!("platform_globals_probe.js")).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    let actual: serde_json::Value =
        serde_json::from_str(&result.to_rust_string_lossy(scope)).unwrap();
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("platform_globals_chrome158.json")).unwrap();
    use sha2::Digest;
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("platform_globals_probe.js"))
        ),
        expected["probeSha256"].as_str().unwrap(),
        "the committed probe is the one Chrome ran"
    );
    assert_eq!(expected["browser"].as_str().unwrap(), "158.0.8127.108");
    // Compare section by section so a divergence names the exact group, then the exact field.
    let actual_map = actual.as_object().unwrap();
    let expected_map = expected["result"].as_object().unwrap();
    for (section, value) in expected_map {
        if let (Some(actual_section), Some(expected_section)) = (
            actual_map.get(section).and_then(|v| v.as_object()),
            value.as_object(),
        ) {
            for (field, expected_value) in expected_section {
                assert_eq!(
                    actual_section.get(field),
                    Some(expected_value),
                    "section {section}, field {field}"
                );
            }
        }
        assert_eq!(actual_map.get(section), Some(value), "section {section}");
    }
    assert_eq!(&actual, &expected["result"]);
    branch_coverage::save(scope);
    reset();
}

/// The URL component / query backend setters apply the change and return the result's
/// components, and — defensively — return `None` instead of panicking when the serialized
/// `href` does not re-parse (B7). `platform_globals.js` keeps the current components on `None`.
#[test]
fn url_backend_setters_apply_and_degrade_without_panicking() {
    // A well-formed href round-trips, so the setters return components JSON.
    let member = url_set_member("https://user@host.example:81/p?q#h", "hash", "frag")
        .expect("a round-tripping href applies the setter");
    let member: serde_json::Value = serde_json::from_str(&member).unwrap();
    assert_eq!(member["hash"], serde_json::json!("#frag"));
    assert_eq!(member["hostname"], serde_json::json!("host.example"));

    let cleared = url_set_query("https://host.example/p?stale=1", None)
        .expect("a round-tripping href applies the query setter");
    let cleared: serde_json::Value = serde_json::from_str(&cleared).unwrap();
    assert_eq!(cleared["search"], serde_json::json!(""));

    let set = url_set_query("https://host.example/p", Some("a=1&b=2"))
        .expect("a round-tripping href applies the query setter");
    let set: serde_json::Value = serde_json::from_str(&set).unwrap();
    assert_eq!(set["search"], serde_json::json!("?a=1&b=2"));

    // An unparsable `href` (never produced by the backend, but we must not panic on it) yields
    // `None` from both setters rather than aborting the isolate.
    assert_eq!(url_set_member("not a url", "hash", "x"), None);
    assert_eq!(url_set_query("not a url", Some("a=1")), None);
    assert_eq!(url_set_query("not a url", None), None);
}

#[test]
fn text_decoder_legacy_encodings_and_streaming() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body>");
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(scope, r#"(() => {
      const a=new TextDecoder('utf-16le');
      const stream=[a.decode(Uint8Array.of(255),{stream:true}),a.decode(Uint8Array.of(254,65),{stream:true}),a.decode(Uint8Array.of(0))];
      const order=[]; try {new TextDecoder({toString(){order.push('label');return 'nope'}},{get fatal(){order.push('fatal');return true}})} catch(e){order.push(e.name)}
      return JSON.stringify({values:[new TextDecoder('utf-16le').decode(Uint8Array.of(65,0)),new TextDecoder('utf-16be').decode(Uint8Array.of(0,65)),new TextDecoder('windows-1252').decode(Uint8Array.of(233,128)),new TextDecoder('Shift_JIS').decode(Uint8Array.of(130,160))],stream,order});
    })()"#).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .and_then(|s| s.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)))
        .to_rust_string_lossy(scope);
    let result: serde_json::Value = serde_json::from_str(&result).unwrap();
    assert_eq!(
        result,
        serde_json::json!({"values":["A","A","é€","あ"],"stream":["","","A"],"order":["label","fatal","RangeError"]})
    );
    reset();
}

#[test]
fn text_decoder_659_matches_chrome158() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body>");
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(scope, include_str!("text_decoder_659_probe.js")).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    let actual: serde_json::Value =
        serde_json::from_str(&result.to_rust_string_lossy(scope)).unwrap();
    let control: serde_json::Value =
        serde_json::from_str(include_str!("text_decoder_659_chrome158.json")).unwrap();
    use sha2::Digest;
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("text_decoder_659_probe.js"))
        ),
        control["probeSha256"].as_str().unwrap()
    );
    assert_eq!(control["browser"], "158.0.8127.88");
    assert_eq!(actual, control["result"]);
    reset();
}

#[test]
fn text_decoder_input_brands_and_option_types() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body>");
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(
        scope,
        r#"(() => {
      const d=new TextDecoder('windows-1252');
      const buffer=Uint8Array.of(0,128,0).buffer, view=new DataView(buffer,1,1);
      Object.defineProperty(DataView,Symbol.hasInstance,{value(){throw Error('intercepted')}});
      Object.defineProperty(ArrayBuffer,Symbol.hasInstance,{value(){throw Error('intercepted')}});
      let errors=0;
      for(const value of [0,'x',true,Symbol()]) {
        try { new TextDecoder('utf-8',value) } catch(e) { if(e.name==='TypeError') errors++ }
        try { d.decode(undefined,value) } catch(e) { if(e.name==='TypeError') errors++ }
      }
      const fatal=new TextDecoder('shift_jis',{fatal:true});
      try { fatal.decode(Uint8Array.of(130,32),{stream:true}) } catch(e) {}
      const recovery=fatal.decode(Uint8Array.of(65),{stream:true});
      const feff=new TextDecoder('gb18030').decode(Uint8Array.of(132,49,149,51));
      return d.decode(view)==='€' && errors===8 && recovery===' A' && feff==='\uFEFF';
    })()"#,
    )
    .unwrap();
    let result = v8::Script::compile(scope, source, None)
        .and_then(|s| s.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    assert!(result.is_true());
    reset();
}

#[test]
fn text_decoder_missing_stream_state_throws_instead_of_panicking() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body>");
    crate::browser_env::run_js_checked(scope, "globalThis.savedDecoder=new TextDecoder('shift_jis'); savedDecoder.decode(Uint8Array.of(130),{stream:true});");
    text_codecs::clear_registry_for_test(scope);
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(scope, "(() => { try { savedDecoder.decode(Uint8Array.of(160),{stream:true}); return false } catch(e) { return e.name==='TypeError' && e.message==='TextDecoder stream state is unavailable' && savedDecoder.decode(Uint8Array.of(65))==='A' && new TextDecoder('windows-1252').decode(Uint8Array.of(128))==='€' } })()").unwrap();
    let result = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    assert!(result.is_true());
    reset();
}

/// Private brands, including live searchParams, match Chrome clone rejection.
#[test]
fn platform_clone_brands_match_chrome158() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body>");
    let global = context.global(scope);
    bind_method(
        scope,
        global,
        "structuredClone",
        worker_scope::structured_clone,
    );
    v8::tc_scope!(let scope, scope);
    let probe = include_str!("platform_clone_probe.js");
    let source = v8::String::new(scope, probe).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    let actual: serde_json::Value =
        serde_json::from_str(&result.to_rust_string_lossy(scope)).unwrap();
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("platform_clone_chrome158.json")).unwrap();
    use sha2::Digest;
    assert_eq!(expected["version"], "158.0.8127.88");
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(probe.as_bytes())),
        expected["probeSha256"].as_str().unwrap()
    );
    assert_eq!(actual, expected["result"]);
    reset();
}

#[test]
fn text_decoder_fatal_ascii_stream_history_remains_incremental() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body>");
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(scope, r#"(() => {
      const decoder=new TextDecoder('utf-8',{fatal:true}), results=[];
      for(let index=0;index<10;index++)results.push(decoder.decode(Uint8Array.of(65),{stream:true}));
      results.push(decoder.decode(Uint8Array.of(226,130),{stream:true}));
      results.push(decoder.decode(Uint8Array.of(172)));
      results.push(decoder.decode(Uint8Array.of(66)));
      return JSON.stringify(results);
    })()"#).unwrap();
    let actual = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    assert_eq!(
        actual.to_rust_string_lossy(scope),
        r#"["A","A","A","A","A","A","A","A","A","A","","€","B"]"#
    );
    reset();
}

#[test]
fn text_decoder_collection_preserves_other_live_streams() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body>");
    run_js_checked(scope, "globalThis.liveDecoder=new TextDecoder('utf-8'); liveDecoder.decode(Uint8Array.of(226,130),{stream:true}); (()=>{for(let i=0;i<32;i++)new TextDecoder('shift_jis').decode(Uint8Array.of(130),{stream:true})})();");
    scope.low_memory_notification();
    scope.low_memory_notification();
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(scope, "liveDecoder.decode(Uint8Array.of(172))==='€' && new TextDecoder('shift_jis').decode(Uint8Array.of(130,160))==='あ'").unwrap();
    let actual = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    assert!(actual.is_true());
    reset();
}

#[test]
fn event_abort_after_detached_target_collection_keeps_live_targets_correct() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body>");
    run_js_checked(
        scope,
        r#"(() => {
      globalThis.controller=new AbortController();globalThis.calls=[];
      let detached=document.createElement('button');
      detached.addEventListener('probe',()=>calls.push('dead'),{signal:controller.signal});
      globalThis.deadTarget=new WeakRef(detached);
      document.body.addEventListener('probe',()=>calls.push('aborted'),{signal:controller.signal});
      document.body.addEventListener('probe',()=>calls.push('live'));
    })()"#,
    );
    for _ in 0..3 {
        scope.perform_microtask_checkpoint();
        scope.low_memory_notification();
    }
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(scope, "(() => {const collected=deadTarget.deref()===undefined;controller.abort();controller.abort();document.body.dispatchEvent(new Event('probe'));return JSON.stringify([collected,calls,controller.signal.aborted])})()").unwrap();
    let actual = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    assert_eq!(
        actual.to_rust_string_lossy(scope),
        r#"[true,["live"],true]"#
    );
    reset();
}

#[test]
fn error_event_subclass_from_plain_host_realm_preserves_legacy_arguments() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let main = v8::Context::new(scope, Default::default());
    let foreign = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, main);
    install_independent_html_checked(scope, "<!doctype html><body>");
    let global = main.global(scope);
    let key = v8::String::new(scope, "ErrorEvent").unwrap();
    let constructor = global.get(scope, key.into()).unwrap();
    let event = {
        let scope = &mut v8::ContextScope::new(scope, foreign);
        let global = foreign.global(scope);
        let key = v8::String::new(scope, "HostErrorEvent").unwrap();
        global.set(scope, key.into(), constructor);
        let source = v8::String::new(
            scope,
            "new (class extends HostErrorEvent {})('error',{message:'foreign',cancelable:true})",
        )
        .unwrap();
        v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap()
    };
    let key = v8::String::new(scope, "hostEvent").unwrap();
    global.set(scope, key.into(), event);
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(scope, r#"(() => {
      let seen;window.onerror=function(...args){seen=[args.length,args[0]==='foreign',this===window];return true};
      const accepted=dispatchEvent(hostEvent);window.onerror=null;
      return JSON.stringify([seen,accepted,hostEvent.defaultPrevented]);
    })()"#).unwrap();
    let actual = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    assert_eq!(
        actual.to_rust_string_lossy(scope),
        "[[5,true,true],false,true]"
    );
    reset();
}

#[test]
fn bare_host_realm_listener_error_does_not_skip_other_dom_listeners() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let main = v8::Context::new(scope, Default::default());
    let foreign = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, main);
    install_independent_html_checked(scope, "<!doctype html><body>");
    let callback = {
        let scope = &mut v8::ContextScope::new(scope, foreign);
        let source = v8::String::new(
            scope,
            "(function foreignListener(){throw new Error('bare host callback')})",
        )
        .unwrap();
        v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap()
    };
    let global = main.global(scope);
    let key = v8::String::new(scope, "foreignListener").unwrap();
    global.set(scope, key.into(), callback);
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(
        scope,
        r#"(() => {
      const rows=[];window.onerror=()=>{rows.push('wrong realm');return true};
      document.body.addEventListener('probe',foreignListener);
      document.body.addEventListener('probe',()=>rows.push('next listener'));
      const accepted=document.body.dispatchEvent(new Event('probe'));window.onerror=null;
      return JSON.stringify([accepted,rows]);
    })()"#,
    )
    .unwrap();
    let actual = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    assert_eq!(
        actual.to_rust_string_lossy(scope),
        r#"[true,["next listener"]]"#
    );
    reset();
}

#[test]
fn text_decoder_host_guard_invalid_token_or_view_leaves_split_stream_intact() {
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    let native = v8::Function::new(scope, text_codecs::native).unwrap();
    let code = v8::String::new(
        scope,
        r#"(codec)=>{
        const token=codec('open','utf-16le'),bytes=Uint8Array.of(65,0);
        const first=codec('decode',token,bytes.subarray(0,1),false,true);
        const rejected=[
            codec('open','replacement')===null,
            codec('decode',null,bytes,true,true)===undefined,
            codec('decode',{},bytes,true,true)===undefined,
            codec('decode',token,bytes.buffer,true,true)===undefined
        ];
        const last=codec('decode',token,new DataView(bytes.buffer,1,1),true,true);
        return JSON.stringify([first,rejected,last]);
    }"#,
    )
    .unwrap();
    let value = v8::Script::compile(scope, code, None)
        .unwrap()
        .run(scope)
        .unwrap();
    let probe = v8::Local::<v8::Function>::try_from(value).unwrap();
    let receiver = v8::undefined(scope);
    let result = probe
        .call(scope, receiver.into(), &[native.into()])
        .unwrap();
    assert_eq!(
        result.to_rust_string_lossy(scope),
        r#"["",[true,true,true,true],"A"]"#
    );
}

fn check_fatal_decoder(worker: bool, mode: DomConformance, extended: bool) {
    use sha2::Digest;
    let isolate = &mut tests::plain_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    {
        let scope = &mut v8::ContextScope::new(scope, context);
        set_dom_conformance(scope, mode);
    }
    if worker {
        install_worker_global_scope(scope, context).unwrap();
    }
    let scope = &mut v8::ContextScope::new(scope, context);
    if !worker {
        install_independent_html_checked(scope, "<!doctype html>");
    }
    v8::tc_scope!(let scope,scope);
    let (probe, fixture, version_key) = if extended {
        (
            include_str!("text_decoder_recovery_0812_probe.js"),
            include_str!(
                "../../../harness/dom-wpt/oracles/text-decoder-recovery-0812-chrome158.json"
            ),
            "chromeVersion",
        )
    } else {
        (
            include_str!("text_decoder_fatal_probe.js"),
            include_str!("text_decoder_fatal_chrome158.json"),
            "version",
        )
    };
    let oracle: serde_json::Value = serde_json::from_str(fixture).unwrap();
    assert_eq!(oracle[version_key], "158.0.8127.88");
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(probe.as_bytes())),
        oracle["probeSha256"]
    );
    let source = v8::String::new(scope, probe).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    let rows: serde_json::Value =
        serde_json::from_str(&result.to_rust_string_lossy(scope)).unwrap();
    let key = if mode == DomConformance::Spec {
        if extended {
            "standardResetOracle"
        } else {
            "standardExpected"
        }
    } else if extended {
        "chromeObserved"
    } else {
        "result"
    };
    assert_eq!(rows, oracle[key]);
    if !worker {
        branch_coverage::save(scope);
    }
    reset();
}

#[test]
fn text_decoder_fatal_streams_window_match_chrome158() {
    check_fatal_decoder(false, DomConformance::Chrome158, false);
}
#[test]
fn text_decoder_fatal_streams_worker_match_chrome158() {
    check_fatal_decoder(true, DomConformance::Chrome158, false);
}
#[test]
fn text_decoder_fatal_streams_window_reset_in_spec_mode() {
    check_fatal_decoder(false, DomConformance::Spec, false);
}
#[test]
fn text_decoder_fatal_streams_worker_reset_in_spec_mode() {
    check_fatal_decoder(true, DomConformance::Spec, false);
}

#[test]
fn iso2022_fatal_split_escape_recovers_in_both_profiles() {
    tests::init_v8();
    for mode in [DomConformance::default(), DomConformance::Spec] {
        let isolate = &mut tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::set_dom_conformance(scope, mode);
        crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body>");
        let source =
            v8::String::new(scope, include_str!("iso2022_fatal_recovery_probe.js")).unwrap();
        let value = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        assert_eq!(
            value.to_rust_string_lossy(scope),
            r#"["","","","","","TypeError","A",""]"#
        );
        crate::browser_env::reset();
    }
}

#[test]
fn text_decoder_recovery_all_partitions_window_chrome() {
    check_fatal_decoder(false, DomConformance::Chrome158, true);
}
#[test]
fn text_decoder_recovery_all_partitions_worker_chrome() {
    check_fatal_decoder(true, DomConformance::Chrome158, true);
}
#[test]
fn text_decoder_recovery_all_partitions_window_spec() {
    check_fatal_decoder(false, DomConformance::Spec, true);
}
#[test]
fn text_decoder_recovery_all_partitions_worker_spec() {
    check_fatal_decoder(true, DomConformance::Spec, true);
}

#[test]
fn text_decoder_buffer_source_profiles_match_independent_controls() {
    use sha2::Digest;
    let probe = include_str!("text_decoder_input_0812_probe.js");
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../../harness/dom-wpt/oracles/text-decoder-input-0812-shared-profile.json"
    ))
    .unwrap();
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(probe.as_bytes())),
        oracle["probeSha256"]
    );
    for worker in [false, true] {
        for mode in [DomConformance::Chrome158, DomConformance::Spec] {
            let isolate = &mut tests::plain_isolate();
            v8::scope!(let scope,isolate);
            let context = v8::Context::new(scope, Default::default());
            {
                let scope = &mut v8::ContextScope::new(scope, context);
                set_dom_conformance(scope, mode);
            }
            if worker {
                install_worker_global_scope(scope, context).unwrap();
            }
            let scope = &mut v8::ContextScope::new(scope, context);
            if !worker {
                install_independent_html_checked(scope, "<!doctype html><body>");
            }
            v8::tc_scope!(let scope,scope);
            let source = v8::String::new(scope, probe).unwrap();
            let value = v8::Script::compile(scope, source, None)
                .and_then(|code| code.run(scope))
                .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
            let actual: serde_json::Value =
                serde_json::from_str(&value.to_rust_string_lossy(scope)).unwrap();
            let key = if mode == DomConformance::Spec {
                "standardExpected"
            } else {
                "chromeObserved"
            };
            assert_eq!(actual, oracle[key], "worker={worker} mode={mode:?}");
            reset();
        }
    }
}

#[test]
fn text_decoder_nonfatal_detachment_in_options_copies_empty_input() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope,isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body>");
    run_js_checked(
        scope,
        r#"(()=>{for(const input of [Uint8Array.of(65,66).buffer,Uint8Array.of(65,66)]){const buffer=ArrayBuffer.isView(input)?input.buffer:input;const actual=new TextDecoder().decode(input,{get stream(){buffer.transfer();return false}});if(actual!=='')throw Error('detached input was not empty')}})()"#,
    );
    reset();
}
