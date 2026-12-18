//! Internal guard tests. Only trusted host code can supply the callbacks and
//! private capabilities tested here. Page code cannot change them.
use super::*;

#[test]
fn canvas_guard_bad_state_cannot_detach_a_live_bitmap() {
    let result = canvas_host_probe(
        r#"(()=>{
      const host=__canvasRestoreHost,bitmap={};
      host.setImageSourceState(bitmap,'image-bitmap');
      const stored=host.setImageSourcePixels(bitmap,1,1,new Uint8Array([5,6,7,255]));
      let calls=0;
      const updated=host.setImageSourceState(bitmap,{toString(){++calls;return 'detached-image-bitmap'}});
      return [stored,updated===undefined,calls,host.imageSourceState(bitmap),host.bitmapSize(bitmap),
        host.isImageData(null),host.colorRecord(null),host.offscreenContextSource(17),
        host.bindOffscreenContext(false,{}),host.setImageSourceState(document.createElement('img'),'video')===undefined];
    })()"#,
    );
    assert_eq!(
        result,
        r#"[true,true,0,2,[1,1],false,null,null,false,true]"#
    );
}

// Keep the engine-only callbacks local to the test function.
fn canvas_guard_probe(
    scope: &mut v8::PinScope,
    api: v8::Local<v8::Object>,
    source: &str,
) -> String {
    let probe = v8::Local::<v8::Function>::try_from(eval(scope, source)).unwrap();
    let receiver = v8::undefined(scope);
    probe
        .call(scope, receiver.into(), &[api.into()])
        .unwrap()
        .to_rust_string_lossy(scope)
}

#[test]
fn canvas_guard_primitive_inputs_cannot_publish_frame_pattern_or_reset_records() {
    with_page("<!doctype html><canvas></canvas>", |scope| {
        let api = v8::Object::new(scope);
        bind_method(scope, api, "frame", native_canvas_frame_record);
        bind_method(scope, api, "pattern", native_canvas_pattern_record);
        bind_method(scope, api, "float16", image_data::float16);
        bind_method(scope, api, "reset", image_data::canvas_reset);
        let result = canvas_guard_probe(
            scope,
            api,
            r#"(api)=>{
            const key={},frame={},pattern={},raw=new ArrayBuffer(6);
            api.frame(key,frame);
            api.pattern(key,pattern);
            const view=api.float16(raw);
            return JSON.stringify([api.frame(null,frame)===undefined,api.pattern(Symbol(),pattern)===undefined,
                api.frame(key)===frame,api.pattern(key)===pattern,Reflect.ownKeys(key).length,
                api.reset(false,()=>{})===undefined,api.reset(document.querySelector('canvas')),
                api.float16(new Uint8Array(raw))===undefined,view.buffer===raw,view.length]);
        }"#,
        );
        assert_eq!(result, "[true,true,true,true,0,true,true,true,true,3]");
    });
}

#[test]
fn canvas_guard_missing_origin_delays_verification_without_granting_pixel_access() {
    with_page("<!doctype html>", |scope| {
        let token = v8::String::new(scope, "https://canvas.test").unwrap();
        scope.get_current_context().set_security_token(token.into());
        let api = v8::Object::new(scope);
        bind_method(scope, api, "capture", native_canvas_capture_document_origin);
        bind_method(scope, api, "same", native_canvas_same_document_origin);
        let result = canvas_guard_probe(
            scope,
            api,
            r#"(api)=>{
            const origin='https://canvas.test',doc=()=>document.implementation.createHTMLDocument('');
            const a=doc(),b=doc();
            api.capture(null,origin);
            api.capture(a);
            api.capture(b,origin);
            const before=api.same(a,b);
            api.capture(a,origin);
            return JSON.stringify([before,api.same(a,b),api.same(null,b),api.same(a,1),api.same(null,null)]);
        }"#,
        );
        assert_eq!(result, "[false,true,false,false,false]");
    });
}

#[test]
fn canvas_guard_image_service_requires_own_data_and_callable_ensure() {
    use crate_surface::run_engine_script;
    with_page("<!doctype html><img>", |scope| {
        let image = object(
            scope,
            "globalThis.imageForTest=document.querySelector('img')",
        );
        assert!(collection_records::image_creation_service(scope, image).is_some());
        run_engine_script(
            scope,
            r#"
            globalThis.calls=[];
            delete __tsNs.imageStateService;
            delete __tsNs.imagePngActivate;
        "#,
        )
        .unwrap();
        assert!(collection_records::image_creation_service(scope, image).is_none());
        run_engine_script(scope,r#"
            for (const key of ['imagePngActivate','imageStateService'])
                Object.defineProperty(__tsNs,key,{configurable:true,get(){calls.push(key);throw Error(key)}});
        "#).unwrap();
        image_png::activate(scope);
        assert!(collection_records::image_creation_service(scope, image).is_none());
        run_engine_script(
            scope,
            r#"
            Object.defineProperty(__tsNs,'imageStateService',{value:{ensure:42}});
        "#,
        )
        .unwrap();
        image_png::start(scope, &[image]);
        assert_eq!(json(scope, "calls"), "[]");
        run_engine_script(
            scope,
            r#"
            __tsNs.imageStateService.ensure=image=>calls.push(image===imageForTest);
        "#,
        )
        .unwrap();
        image_png::start(scope, &[image]);
        assert_eq!(json(scope, "calls"), "[true]");
    });
}

#[test]
fn canvas_guard_termination_interrupts_image_start_and_preserves_pending_source() {
    with_page("<!doctype html><img>", |scope| {
        let image = object(
            scope,
            "globalThis.imageForTest=document.querySelector('img')",
        );
        crate_surface::run_engine_script(scope,r#"
            globalThis.calls=[];
            Object.defineProperty(__tsNs,'imageStateService',{value:{ensure(image){calls.push(image===imageForTest)}}});
        "#).unwrap();
        v8::tc_scope!(let scope,scope);
        scope.terminate_execution();
        let code = v8::String::new(scope, "1").unwrap();
        let _ = v8::Script::compile(scope, code, None).and_then(|script| script.run(scope));
        image_png::start(scope, &[image]);
        assert!(scope.has_terminated() || scope.is_execution_terminating());
        scope.cancel_terminate_execution();
        scope.reset();
        assert_eq!(json(scope, "calls"), "[]");
        image_png::start(scope, &[image]);
        assert_eq!(json(scope, "calls"), "[true]");
    });
}

#[test]
fn canvas_guard_private_record_kind_does_not_coerce_platform_brands() {
    with_page("<!doctype html>", |scope| {
        let image = object(scope, "new Image()");
        let record = object(
            scope,
            "({kind:{toString(){throw Error('brand conversion')}}})",
        );
        assert!(collection_records::set(scope, image, record.into()));
        assert!(!collection_records::is_uncloneable_platform_object(
            scope, image
        ));
        let url = object(scope, "new URL('https://canvas.test/image.png')");
        assert!(collection_records::is_uncloneable_platform_object(
            scope, url
        ));
    });
}

#[test]
fn canvas_guard_image_service_propagates_descriptor_errors_to_the_host() {
    with_page("<!doctype html><img><svg></svg>", |scope| {
        let image = object(scope, "document.querySelector('img')");
        let namespace = crate_surface::engine_namespace(scope).unwrap();
        let global = scope.get_current_context().global(scope);
        let proxy = object(
            scope,
            r#"new Proxy({},{getOwnPropertyDescriptor(_,key){throw key}})"#,
        );
        collection_records::register(scope);
        crate_surface::share_engine_namespace(scope, global, proxy);
        {
            v8::tc_scope!(let scope,scope);
            assert!(collection_records::image_creation_service(scope, image).is_none());
            assert_eq!(
                scope.exception().unwrap().to_rust_string_lossy(scope),
                "imageStateService"
            );
            scope.reset();
        }
        let result = eval(
            scope,
            r#"(()=>{try{__getSVGLengthCreationService(document.querySelector('svg'))}catch(e){return e}})()"#,
        );
        assert_eq!(result.to_rust_string_lossy(scope), "svgLengthFactory");
        crate_surface::share_engine_namespace(scope, global, namespace);
        assert!(collection_records::image_creation_service(scope, image).is_some());
    });
}

#[test]
fn canvas_guard_png_activation_waits_for_a_document() {
    let isolate = &mut crate::browser_env::tests::plain_isolate();
    v8::scope!(let scope,isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate_surface::run_engine_script(
        scope,
        "globalThis.starts=0; __tsNs.imagePngActivate=()=>starts++",
    )
    .unwrap();
    image_png::activate(scope);
    assert_eq!(json(scope, "starts"), "0");
    install_with_html_checked(scope, "<!doctype html><img>");
    crate_surface::run_engine_script(
        scope,
        r#"
        Object.defineProperty(__tsNs,'imagePngActivate',{value:doc=>{if(doc===document)starts++}});
    "#,
    )
    .unwrap();
    image_png::activate(scope);
    assert_eq!(json(scope, "starts"), "1");
    reset();
}

// A snapshot template key belongs to one context's callback table. A bare
// context must never dispatch a key from a context that was not restored.
#[test]
fn canvas_guard_native_constructor_drops_unresolved_snapshot_keys() {
    let isolate = &mut crate::browser_env::tests::plain_isolate();
    v8::scope!(let scope,isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    let key = v8::Integer::new_from_unsigned(scope, 0);
    let api = v8::Object::new(scope);
    let factory = v8::Function::builder(make_native_dom_function)
        .data(key.into())
        .build(scope)
        .unwrap();
    let dispatch = v8::Function::builder(native_dom_function_dispatch)
        .data(key.into())
        .build(scope)
        .unwrap();
    let valid = native_function_factory(scope);
    for (name, function) in [
        ("factory", factory),
        ("dispatch", dispatch),
        ("valid", valid),
    ] {
        let name = v8::String::new(scope, name).unwrap();
        api.create_data_property(scope, name.into(), function.into());
    }
    let result = canvas_guard_probe(
        scope,
        api,
        r#"(api)=>{
        let calls=0;
        class Sink {constructor(value){calls++;this.value=value}}
        const missing=api.factory(Sink,'Sink',1,true,true);
        const skipped=api.dispatch('stale');
        const C=api.valid(Sink,'Sink',1,true,true);
        const instance=new C(42);
        return JSON.stringify([missing===undefined,skipped===undefined,calls,instance.value,instance instanceof C]);
    }"#,
    );
    assert_eq!(result, "[true,true,1,42,true]");
}

#[test]
fn canvas_guard_missing_native_delegates_cannot_fall_back_to_guest_reflect() {
    with_page("<!doctype html>", |scope| {
        let api = v8::Object::new(scope);
        let invalid = eval(scope, "[null,false,false]");
        let missing_construct = eval(
            scope,
            "[(value)=>{globalThis.callbackValue=value},false,true,null]",
        );
        for (name, table) in [("invalid", invalid), ("missing", missing_construct)] {
            let function = v8::Function::builder(native_dom_function_dispatch)
                .data(table)
                .build(scope)
                .unwrap();
            let name = v8::String::new(scope, name).unwrap();
            api.create_data_property(scope, name.into(), function.into());
        }
        let result = canvas_guard_probe(
            scope,
            api,
            r#"(api)=>{
            const construct=Reflect.construct;
            let guestCalls=0;
            Reflect.construct=()=>{guestCalls++;throw Error('guest')};
            try {
                const rejected=api.invalid()===undefined;
                const unused=new api.missing(99);
                const noCall=globalThis.callbackValue===undefined;
                api.missing(17);
                return JSON.stringify([rejected,unused instanceof api.missing,noCall,globalThis.callbackValue,guestCalls]);
            } finally {Reflect.construct=construct}
        }"#,
        );
        assert_eq!(result, "[true,true,true,17,0]");
    });
}

#[test]
fn canvas_guard_presentation_requires_a_callable_own_capability_and_can_recover() {
    with_page("<!doctype html><canvas></canvas>", |scope| {
        let original = crate_surface::engine_namespace(scope).unwrap();
        let global = scope.get_current_context().global(scope);
        // Model a host switching to an incompatible private engine context.
        eval(scope, "globalThis.guestCalls=0");
        for bad in [
            "Object.create({setAnimationPresentation(){guestCalls++}})",
            "({get setAnimationPresentation(){throw Error('unavailable')}})",
            "({setAnimationPresentation:false})",
        ] {
            let shared = object(scope, bad);
            crate_surface::share_engine_namespace(scope, global, shared);
            assert!(!set_animation_presentation(
                scope,
                AnimationPresentation::Disabled
            ));
        }
        crate_surface::share_engine_namespace(scope, global, original);
        assert_eq!(json(scope, "guestCalls"), "0");
        assert!(set_animation_presentation(
            scope,
            AnimationPresentation::Disabled
        ));
        assert!(set_animation_presentation(
            scope,
            AnimationPresentation::Enabled
        ));
    });
}
