use turbo_dom_browser_env::browser_env::{
    get_interface_record, install_mutation_consumer, install_with_html, reset_isolate,
};

fn eval<'s>(scope: &mut v8::PinScope<'s, '_>, source: &str) -> v8::Local<'s, v8::Value> {
    let source = v8::String::new(scope, source).unwrap();
    v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
}

#[test]
fn host_image_state_survives_reentrant_source_notifications() {
    let platform = v8::new_default_platform(0, false).make_shared();
    v8::V8::initialize_platform(platform);
    v8::V8::initialize();
    let isolate = &mut v8::Isolate::new(Default::default());
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_with_html(scope, "<!doctype html><body></body>");
        let document = eval(scope, "document").to_object(scope).unwrap();
        let record = get_interface_record(scope, document).unwrap();
        let key = v8::String::new(scope, "hostRecord").unwrap();
        context.global(scope).set(scope, key.into(), record);
        let callback = eval(
            scope,
            r#"
          globalThis.notifications=[];
          event=>{
            if(event.type!=='attributes'||event.attributeName!=='src')return;
            const image=event.target,src=image.getAttribute('src');
            const inline=src.startsWith('data:');
            hostRecord.imageHost.setState(image,{complete:inline,
              naturalWidth:inline?3:0,naturalHeight:inline?2:0,currentSrc:src});
            notifications.push([image.complete,image.naturalWidth,image.naturalHeight]);
          }
        "#,
        );
        assert!(install_mutation_consumer(
            scope,
            document,
            v8::Local::<v8::Function>::try_from(callback).unwrap()
        ));
        let result = eval(scope, r#"
          const factory=new Image();factory.src='https://example.test/a.png';
          const created=document.createElement('img');created.setAttribute('src','https://example.test/b.svg');
          const png=new Image();png.src='data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAMAAAACCAYAAACddGYaAAAAEUlEQVR4nGP4z8DwH4YZkDkAm34L9XKwuTwAAAAASUVORK5CYII=';
          const svg=document.createElement('img');svg.src='data:image/svg+xml,%3Csvg xmlns="http://www.w3.org/2000/svg" width="3" height="2"/%3E';
          const row=image=>[image.complete,image.naturalWidth,image.naturalHeight,image.currentSrc===image.getAttribute('src')];
          JSON.stringify({notifications,images:[factory,created,png,svg].map(row)})
        "#).to_rust_string_lossy(scope);
        assert_eq!(
            result,
            r#"{"notifications":[[false,0,0],[false,0,0],[true,3,2],[true,3,2]],"images":[[false,0,0,true],[false,0,0,true],[true,3,2,true],[true,3,2,true]]}"#
        );
    }
    reset_isolate(isolate);
}
