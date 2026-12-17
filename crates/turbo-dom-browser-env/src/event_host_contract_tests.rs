//! Host input and bootstrap contracts, checked without changing private records.
use super::*;
use crate::host_internals as host;

#[test]
fn profile_reader_rejects_unknown_decisions_without_coercion() {
    with_page("<!doctype html><body>", |scope| {
        let result = run_engine_script(
            scope,
            r#"
          const mode=__tsNs.domSpecMode;
          let reads=0;
          const bad={toString(){++reads;return "touch-contact-batch"}};
          const messages=[];
          for (const key of ["not-a-decision",bad]) {
            try { mode(document,key); }
            catch(e){ messages.push(e.name+":"+e.message); }
          }
          return JSON.stringify([mode(document),mode(document,"touch-contact-batch"),reads,...messages]);
        "#,
        ).unwrap();
        assert_eq!(
            result.to_rust_string_lossy(scope),
            r#"[false,false,0,"TypeError:Unknown DOM profile decision","TypeError:Unknown DOM profile decision"]"#
        );
    });
}

#[test]
fn style_cache_host_keys_reject_non_nodes_and_skip_sparse_notifications() {
    with_page("<!doctype html><div></div>", |scope| {
        register_css_parser(scope);
        let result = json(
            scope,
            r#"(()=>{
          const node=document.querySelector('div');
          const version=__computedStyleSelectorVersion;
          const generation=__computedStyleGeneration;
          const touch=__computedStyleTouch;
          const filter=__computedStyleFilter;
          const invalid=[null,Object.create(Element.prototype)];
          const rejected=invalid.every(value=>version(value)===undefined && generation(value,7)===undefined);
          let reads=0;
          filter(null,{get classes(){++reads;throw Error("guest getter")}});
          const before=generation(node,7);
          touch(null);
          const unchanged=before===generation(node,7);
          touch([,null,node],true);
          return [rejected,reads,unchanged,typeof version(node),generation(node,7)!==before,
            __parseCssNative("x{color:red}","future-mode")===__parseCssNative("x{color:red}")];
        })()"#,
        );
        assert_eq!(result, r#"[true,0,true,"number",true,true]"#);
    });
}

#[test]
fn detached_window_cannot_be_authorized_as_a_host_event_target() {
    with_page("<!doctype html><body>", |scope| {
        let document = object(scope, "document");
        let context = v8::Context::new(scope, Default::default());
        let proxy = context.global(scope);
        context.detach_global();
        assert!(proxy.get_creation_context(scope).is_none());
        assert!(!register_native_event_target(scope, proxy));
        let key = v8::String::new(scope, "detached").unwrap();
        let global = scope.get_current_context().global(scope);
        assert_eq!(global.set(scope, key.into(), proxy.into()), Some(true));
        assert_eq!(
            json(
                scope,
                r#"(()=>{
          try {new MouseEvent('move',{sourceCapabilities:detached});}
          catch(error){return error.name}
        })()"#
            ),
            r#""TypeError""#
        );
        assert!(!composed_contains_node(scope, proxy, document));
        assert!(!composed_contains_node(scope, document, proxy));
        assert!(host::restricted_top_layer_candidates(scope, proxy).is_none());
        assert!(host::restricted_top_layer_candidates(scope, document).is_some());
        host::retire_context(context);
        assert!(node_has_window_owner(scope, document));
    });
}

#[test]
fn document_replacement_rejects_non_documents_and_inert_owners() {
    with_page("<!doctype html><body>original", |scope| {
        let units: Vec<_> = "<body>changed".encode_utf16().collect();
        for source in [
            "document.body",
            "document.implementation.createHTMLDocument('unrelated')",
        ] {
            let item = object(scope, source);
            assert!(matches!(
                crate_surface::replace_document_content(scope, item, &units),
                Err("A browsing-context document is required")
            ));
        }
        let doc = object(scope, "document");
        assert_eq!(json(scope, "document.body.textContent"), r#""original""#);
        crate_surface::replace_document_content(scope, doc, &units).unwrap();
        assert_eq!(json(scope, "document.body.textContent"), r#""changed""#);
    });
}

#[test]
fn reset_refuses_the_previous_child_documents_input_chain() {
    with_page("<!doctype html><body>", |scope| {
        let child = v8::Context::new(scope, Default::default());
        let doc = {
            let scope = &mut v8::ContextScope::new(scope, child);
            install_independent_html_checked(scope, "<!doctype html><button>tap</button>");
            let document = object(scope, "document");
            let button = object(scope, "document.querySelector('button')");
            assert_eq!(
                host::commit_hover_chain(scope, document, &[button]),
                Ok(true)
            );
            assert_eq!(host::hover_chain(scope, document).unwrap(), vec![button]);
            document
        };
        reset();
        assert!(host::hover_chain(scope, doc).is_none());
        assert_eq!(
            host::commit_hover_chain(scope, doc, &[]),
            Err(host::HoverCommitError::Unavailable)
        );
        assert!(matches!(
            host::sequential_focus_navigation(
                scope,
                doc,
                false,
                host::SequentialFocusOrigin::FrameEntry
            ),
            host::SequentialFocusStep::Rejected
        ));
        assert!(host_pointer(scope, doc, "process").is_null());
        host::retire_context(child);
    });
}

#[test]
fn bare_platform_backend_returns_null_for_invalid_url_updates() {
    tests::init_v8();
    let isolate = &mut tests::plain_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_platform_globals(scope).unwrap();
    let result = run_engine_script(
        scope,
        r#"
        const href="https://example.test/a?b=1";
        const native=__tsNs.urlNative;
        return JSON.stringify([native("setMember","bad url","hostname","other.example"),
          native("setQuery","broken","x=1"),
          JSON.parse(native("setQuery",href,"ok=1")).href]);
    "#,
    )
    .unwrap();
    assert_eq!(
        result.to_rust_string_lossy(scope),
        r#"[null,null,"https://example.test/a?ok=1"]"#
    );
    reset();
}

#[test]
fn processing_instruction_blocks_the_structural_top_layer_proof_until_removed() {
    with_page("<!doctype html><body><div></div>", |scope| {
        let doc = object(scope, "document");
        let before = host::restricted_top_layer_candidates(scope, doc).unwrap();
        eval(
            scope,
            "const pi=document.createProcessingInstruction('x-test','ok');
             document.insertBefore(pi,document.documentElement);",
        );
        assert!(host::restricted_top_layer_candidates(scope, doc).is_none());
        eval(scope, "document.removeChild(pi);");
        assert_eq!(
            host::restricted_top_layer_candidates(scope, doc).unwrap(),
            before
        );
    });
}

#[test]
fn host_top_layer_tracks_fullscreen_until_the_target_is_removed() {
    with_page(
        "<!doctype html><body><div id=screenTarget></div>",
        |scope| {
            set_activation_host(scope.get_current_context(), |_, _, query| {
                matches!(
                    query,
                    ActivationQuery::Transient
                        | ActivationQuery::ConsumeTransient
                        | ActivationQuery::FullscreenAllowed
                )
            });
            eval(
                scope,
                "const tasks=[];globalThis.setTimeout=f=>tasks.push(f);",
            );
            capture_popover_scheduler(scope);
            let doc = object(scope, "document");
            let element = object(scope, "const div=document.querySelector('div');div");
            let id = host::handle_of(scope, element).unwrap();
            eval(
                scope,
                "div.requestFullscreen();while(tasks.length)tasks.shift()();",
            );
            scope.perform_microtask_checkpoint();
            assert_eq!(json(scope, "document.fullscreenElement===div"), "true");
            let layer = host::top_layer_membership(scope, doc, 4).unwrap();
            assert_eq!(layer.fullscreen, vec![id]);
            assert_eq!(
                layer.tracked_order,
                Some(vec![(id, host::NativeTopLayerKind::Fullscreen)])
            );
            eval(scope, "div.remove()");
            let layer = host::top_layer_membership(scope, doc, 4).unwrap();
            assert!(layer.fullscreen.is_empty());
            assert_eq!(layer.tracked_order, Some(vec![]));
        },
    );
}

#[test]
fn late_signal_after_document_reset_releases_the_old_subscription() {
    with_page("<!doctype html><button>tap</button>", |scope| {
        eval(
            scope,
            "const ctrl=new AbortController();let calls=0;
             document.querySelector('button').addEventListener('tap',()=>++calls,{signal:ctrl.signal});",
        );
        assert_eq!(native_listener_subscription_count_for_testing(), 1);
        reset();
        assert_eq!(native_listener_subscription_count_for_testing(), 0);
        eval(scope, "ctrl.abort('late')");
        assert_eq!(
            json(scope, "[ctrl.signal.aborted,ctrl.signal.reason,calls]"),
            r#"[true,"late",0]"#
        );
        assert_eq!(native_listener_subscription_count_for_testing(), 0);
    });
}

#[test]
fn non_node_related_target_survives_native_pointer_dispatch() {
    with_page("<!doctype html><div></div>", |scope| {
        let target = object(scope, "document.querySelector('div')");
        let event = object(
            scope,
            r#"
          const peer=new EventTarget(), seen=[];
          document.body.addEventListener('pointerover',e=>seen.push(e.isTrusted,e.relatedTarget===peer));
          new PointerEvent('pointerover',{relatedTarget:peer,bubbles:true})"#,
        );
        dispatch_host_event(scope, event, target);
        assert_eq!(json(scope, "seen"), "[true,true]");
    });
}
