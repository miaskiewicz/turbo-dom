//! turbo-dom#249 Phase B: a startup snapshot of the bootstrapped shell builds and
//! deserializes. A callback missing from the external reference table aborts V8 in
//! `create_blob` or in deserialization, which fails this test.
use super::*;
use std::borrow::Cow;

struct SnapshotInstallGuard(bool);
impl SnapshotInstallGuard {
    fn enable() -> Self {
        Self(SNAPSHOT_PATH_FOR_TEST.with(|value| value.replace(true)))
    }
}
impl Drop for SnapshotInstallGuard {
    fn drop(&mut self) {
        SNAPSHOT_PATH_FOR_TEST.with(|value| value.set(self.0));
    }
}

#[test]
fn public_snapshot_switch_is_process_wide() {
    const CHILD: &str = "TURBO_DOM_SNAPSHOT_SWITCH_TEST_CHILD";
    if std::env::var_os(CHILD).is_some() {
        set_snapshot_install(true);
        assert!(std::thread::spawn(snapshot_path).join().unwrap());
        set_snapshot_install(false);
        assert!(!SNAPSHOT_INSTALL.load(std::sync::atomic::Ordering::Relaxed));
        return;
    }
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "browser_env::crate_surface::startup_snapshot_tests::public_snapshot_switch_is_process_wide",
        ])
        .env(CHILD, "1")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
}

#[test]
fn the_bootstrapped_shell_snapshots_and_deserializes() {
    crate::browser_env::tests::init_v8();
    let blob = startup_snapshot::build().expect("every callback is registered");
    assert!(blob.references.len() > 100, "{}", blob.references.len());
    let params = v8::CreateParams::default()
        .snapshot_blob(blob.data)
        .external_references(Cow::Borrowed(blob.references));
    let isolate = &mut v8::Isolate::new(params);
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    let code = v8::String::new(
        scope,
        "[typeof document.createElement, typeof HTMLElement, typeof Node.prototype.appendChild, Object.getPrototypeOf(window) === Window.prototype].join()",
    )
    .unwrap();
    let result = v8::Script::compile(scope, code, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .to_rust_string_lossy(scope);
    assert_eq!(result, "function,function,function,true");
}

/// A bootstrap that handed V8 a callback outside the table yields no blob instead of
/// aborting V8 in create_blob.
#[test]
fn a_callback_outside_the_table_yields_no_blob() {
    crate::browser_env::tests::init_v8();
    external_refs::UNTABLED_FOR_TEST.with(|extra| extra.set(Some(1)));
    assert!(startup_snapshot::build().is_none());
    assert!(!startup_snapshot::building());
}

/// A failure before `create_blob` (round-1 review #16): the snapshot creator must never be
/// dropped (rusty_v8 aborts the process on that, mid-unwind or not), so each failure leaks
/// it and yields no blob, leaving the thread able to build again. Installs then fall back to
/// running the engine scripts.
#[test]
fn a_failure_before_create_blob_yields_no_blob_without_aborting() {
    use startup_snapshot::{BuildFailure, FAIL_BUILD_FOR_TEST};
    crate::browser_env::tests::init_v8();
    for failure in [
        BuildFailure::IsolateData,
        BuildFailure::Panic,
        BuildFailure::RetainWrapper,
    ] {
        FAIL_BUILD_FOR_TEST.with(|at| at.set(Some(failure)));
        assert!(startup_snapshot::build().is_none(), "{failure:?}");
        FAIL_BUILD_FOR_TEST.with(|at| at.set(None));
        assert!(!startup_snapshot::building(), "{failure:?}");
        assert!(with_tree(|tree| tree.root()).is_none(), "{failure:?}");
    }
    assert_eq!(
        startup_snapshot::RETAINED_FOR_TEST.with(std::cell::Cell::get),
        Some(1),
        "the kept document.body is detected"
    );
    assert!(startup_snapshot::build().is_some());
}

/// The bootstrap stores engine helpers in context slots, whose annex is a heap pointer in
/// the context's embedder data. The blob must not carry that pointer: a context made from
/// it has no slots (reading one must not dereference the build isolate's freed annex).
#[test]
fn a_context_from_the_blob_carries_no_slot_annex() {
    crate::browser_env::tests::init_v8();
    let blob = startup_snapshot::build().expect("every callback is registered");
    let params = v8::CreateParams::default()
        .snapshot_blob(blob.data)
        .external_references(Cow::Borrowed(blob.references));
    let isolate = &mut v8::Isolate::new(params);
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let _scope = &mut v8::ContextScope::new(scope, context);
    assert!(context
        .get_slot::<event_listeners::WindowPhases>()
        .is_none());
    assert!(context.get_slot::<u8>().is_none());
    context.set_slot(std::rc::Rc::new(7u8));
    assert_eq!(context.get_slot::<u8>().as_deref(), Some(&7));
}

/// An embedder that bakes its own startup context (turbo-test's framework layer) gets the
/// window into the same blob: the default context is the embedder's alone (no window, for
/// its non-DOM files), and context [`SNAPSHOT_WINDOW_CONTEXT`] is the embedder's prelude, then
/// the engine bootstrap (the order of a prelude, then an install). With snapshot installs on,
/// every window context the isolate makes (an embedder reusing its isolate makes several)
/// installs its document without running an engine script.
#[test]
fn an_embedder_prelude_shares_the_blob_and_contexts_install_from_it() {
    fn prelude(scope: &mut v8::PinScope) {
        let code = v8::String::new(scope, "globalThis.__prelude = typeof document;").unwrap();
        v8::Script::compile(scope, code, None)
            .unwrap()
            .run(scope)
            .unwrap();
    }
    fn eval(scope: &mut v8::PinScope, code: &str) -> String {
        let code = v8::String::new(scope, code).unwrap();
        let value = v8::Script::compile(scope, code, None)
            .unwrap()
            .run(scope)
            .unwrap();
        value.to_rust_string_lossy(scope)
    }
    crate::browser_env::tests::init_v8();
    let blob = snapshot_blob_with(prelude).expect("every callback is registered");
    let isolate = &mut v8::Isolate::new(blob.create_params());
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        assert_eq!(
            eval(scope, "[__prelude, typeof document, typeof Node].join()"),
            "undefined,undefined,undefined"
        );
    }
    let _snapshot_install = SnapshotInstallGuard::enable();
    for page in ["<p id=x>one</p>", "<p id=x>two</p>"] {
        {
            v8::scope!(let scope, isolate);
            let context =
                v8::Context::from_snapshot(scope, SNAPSHOT_WINDOW_CONTEXT, Default::default())
                    .expect("the blob holds the window context");
            let scope = &mut v8::ContextScope::new(scope, context);
            let before = ENGINE_SCRIPTS_RUN.with(std::cell::Cell::get);
            crate::browser_env::install_with_html_checked(scope, page);
            assert_eq!(
                ENGINE_SCRIPTS_RUN.with(std::cell::Cell::get),
                before,
                "{page}"
            );
            assert_eq!(
                eval(
                    scope,
                    r#"JSON.stringify([new Document(),document.implementation.createHTMLDocument(),new DOMParser().parseFromString('<p>x</p>','text/html')].map(doc=>{const d=Object.getOwnPropertyDescriptor(doc,'location');let error;try{d.set.call(doc,'/test')}catch(e){error=e.name}return [doc.location,d.enumerable,d.configurable,d.get.name,d.set.name,error]}))"#
                ),
                r#"[[null,true,false,"get location","set location","TypeError"],[null,true,false,"get location","set location","TypeError"],[null,true,false,"get location","set location","TypeError"]]"#
            );
            assert_eq!(
                eval(
                    scope,
                    r#"(()=>{let count=0;document.addEventListener('',()=>count++);const e=document.createEvent('Event');let bad=false;try{document.dispatchEvent(e)}catch(error){bad=error.name==='InvalidStateError'}e.initEvent('');document.dispatchEvent(e);document.dispatchEvent(new Event(''));return [bad,count].join()})()"#
                ),
                "true,2"
            );
            assert_eq!(
                eval(scope, "(() => {const c=document.createElement('canvas').getContext('2d'); const image=CSSStyleValue.parse('background-image', 'url(test.png)'); let rejected=false; try{c.createPattern({},'repeat')}catch(e){rejected=e.name==='TypeError'} return [c.createPattern(image,'repeat') instanceof CanvasPattern,rejected,c.createPattern(document.createElement('img'),'repeat')===null].join()})()"),
                "true,true,true"
            );
            assert_eq!(
                eval(scope, "(()=>{const c=new MessageChannel();let count=0;c.port1.addEventListener('x',()=>count++);c.port1.dispatchEvent(new Event('x'));c.port2.postMessage({x:1});try{c.port2.postMessage(()=>{})}catch(e){return [count,e.name,e instanceof DOMException].join()}})()"),
                "1,DataCloneError,true"
            );
            assert_eq!(eval(scope, "(()=>{const c=new MessageChannel(),p=new MessageChannel();c.port2.postMessage(p.port1,[p.port1]);try{c.port2.postMessage(0,[p.port1])}catch(e){return e.name}})()"), "DataCloneError");
            assert_eq!(eval(scope, "(()=>{const f=document.createElement('iframe');document.body.append(f);const src=document.createElement('canvas'),a=src.getContext('2d'),b=f.contentDocument.createElement('canvas').getContext('2d'),p=b.createPattern(src,'repeat');a.fillStyle=p;CanvasPattern.prototype.setTransform.call(p,{a:2});return a.fillStyle===p})()"), "true");
            assert_eq!(
                eval(
                    scope,
                    r#"(()=>{const f=document.createElement('iframe');document.body.append(f);const w=f.contentWindow,p=new w.DOMParser(),d=DOMParser.prototype.parseFromString.call(p,'<root/>','application/xml'),main=w.DOMParser.prototype.parseFromString.call(new DOMParser(),'<root/>','application/xml');let rejected=false;try{DOMParser.prototype.parseFromString.call(new Proxy(p,{}),'<root/>','application/xml')}catch(e){rejected=e.name==='TypeError'}return [Object.getPrototypeOf(d)===w.XMLDocument.prototype,Object.getPrototypeOf(main)===XMLDocument.prototype,rejected].join()})()"#
                ),
                "true,true,true"
            );
            assert_eq!(
                eval(
                    scope,
                    r#"(()=>{const f=document.createElement('iframe');document.body.append(f);const w=f.contentWindow,g=Object.getOwnPropertyDescriptor(Document.prototype,'implementation').get,h=Object.getOwnPropertyDescriptor(w.Document.prototype,'implementation').get,a=h.call(document),b=g.call(w.document),x=DOMImplementation.prototype.createDocument.call(b,null,'root'),y=w.DOMImplementation.prototype.createDocument.call(a,null,'root');return [Object.getPrototypeOf(a)===DOMImplementation.prototype,Object.getPrototypeOf(b)===w.DOMImplementation.prototype,Object.getPrototypeOf(x)===w.XMLDocument.prototype,Object.getPrototypeOf(y)===XMLDocument.prototype].join()})()"#
                ),
                "true,true,true,true"
            );
            let host_image = v8::Object::new(scope);
            set_canvas_image_source_state(scope, host_image, CanvasImageSourceState::VideoFrame);
            let global = scope.get_current_context().global(scope);
            let name = v8::String::new(scope, "snapshotHostImage").unwrap();
            global.set(scope, name.into(), host_image.into());
            assert_eq!(eval(scope, "document.createElement('canvas').getContext('2d').createPattern(snapshotHostImage,'repeat') instanceof CanvasPattern"), "true");
            set_canvas_image_source_state(
                scope,
                host_image,
                CanvasImageSourceState::ClosedVideoFrame,
            );
            assert_eq!(eval(scope, "(() => {try{document.createElement('canvas').getContext('2d').createPattern(snapshotHostImage,'bad')}catch(e){return e.name}})()"), "InvalidStateError");
            let document_key = v8::String::new(scope, "document").unwrap();
            let document = global
                .get(scope, document_key.into())
                .unwrap()
                .to_object(scope)
                .unwrap();
            let record = get_interface_record(scope, document)
                .unwrap()
                .to_object(scope)
                .unwrap();
            let host_key = v8::String::new(scope, "canvasHost").unwrap();
            let canvas_host = record.get(scope, host_key.into()).unwrap();
            let test_key = v8::String::new(scope, "snapshotCanvasHost").unwrap();
            global.set(scope, test_key.into(), canvas_host);
            let origin = v8::String::new(scope, "https://snapshot.example").unwrap();
            scope
                .get_current_context()
                .set_security_token(origin.into());
            assert_eq!(
                eval(
                    scope,
                    "(snapshotCanvasHost.setDocumentOrigin('https://snapshot.example'),true)"
                ),
                "true"
            );
            assert_eq!(eval(scope, "(() => {const svg=document.createElementNS('http://www.w3.org/2000/svg','image');snapshotCanvasHost.setImageSourceState(svg,'svg-image');return document.createElement('canvas').getContext('2d').createPattern(svg,'repeat') instanceof CanvasPattern})()"), "true");
            assert_eq!(eval(scope, "(() => {const svg=document.createElementNS('http://www.w3.org/2000/svg','image');snapshotCanvasHost.setImageSourceState(svg,'svg-image');snapshotCanvasHost.setImageSourcePixels(svg,1,1,new Uint8Array([9,8,7,255]));const c=document.createElement('canvas').getContext('2d');c.fillStyle=c.createPattern(svg,'repeat');c.fillRect(0,0,1,1);return JSON.parse(snapshotCanvasHost.snapshotJSON(c))[0][2].__canvasPattern.rgba.join()})()"), "9,8,7,255");
            let image_key = v8::String::new(scope, "imageHost").unwrap();
            let image_host = record.get(scope, image_key.into()).unwrap();
            let test_key = v8::String::new(scope, "snapshotImageHost").unwrap();
            global.set(scope, test_key.into(), image_host);
            assert_eq!(eval(scope, "(() => {const image=document.createElement('img');snapshotImageHost.setState(image,{complete:true,naturalWidth:1,naturalHeight:1,currentSrc:'data:x'});snapshotCanvasHost.setImageSourcePixels(image,1,1,new Uint8Array([5,6,7,255]));const c=document.createElement('canvas').getContext('2d');c.fillStyle=c.createPattern(image,'repeat');c.fillRect(0,0,1,1);return JSON.parse(snapshotCanvasHost.snapshotJSON(c))[0][2].__canvasPattern.rgba.join()})()"), "5,6,7,255");
            assert_eq!(eval(scope, "(() => {const source={};snapshotCanvasHost.setImageSourceState(source,'video-frame');snapshotCanvasHost.frameRecord(source,{timestamp:7});snapshotCanvasHost.setImageSourceState(source,'closed-video-frame');return snapshotCanvasHost.frameRecord(source).timestamp})()"), "7");
            assert_eq!(eval(scope, "(() => {const color={},fake={};snapshotCanvasHost.colorRecord(color,{matrix:'bt709'});return [snapshotCanvasHost.colorRecord(color).matrix,snapshotCanvasHost.colorRecord(fake),snapshotCanvasHost.frameRecord(color),Reflect.ownKeys(color).length].join()})()"), "bt709,,,0");
            assert_eq!(eval(scope, "(() => {const source={},backing=document.createElement('canvas');snapshotCanvasHost.setImageSourceState(source,'offscreen-canvas');return snapshotCanvasHost.bindOffscreen(source,backing)&&snapshotCanvasHost.offscreenBacking(source)===backing})()"), "true");
            let text = if page.contains("one") { "one" } else { "two" };
            assert_eq!(
                eval(scope, "[__prelude, document.getElementById('x').textContent, document.body.firstChild instanceof HTMLParagraphElement].join()"),
                format!("undefined,{text},true")
            );
        }
        reset();
    }
}

/// An embedder can keep a [`snapshot_blob_with`] blob across processes (V8 rejects bytecode
/// caches made against another blob, and a rebuilt blob is not byte-identical): the table a
/// later process records for it ([`snapshot_references`]) is the one the blob was built with,
/// with a fingerprint that is stable for the binary, so saved bytes deserialize and install.
#[test]
fn saved_blob_bytes_install_with_the_recorded_reference_table() {
    fn prelude(_scope: &mut v8::PinScope) {}
    crate::browser_env::tests::init_v8();
    let blob = snapshot_blob_with(prelude).expect("every callback is registered");
    let saved: &'static [u8] = Box::leak(blob.data.to_vec().into_boxed_slice());
    let (references, fingerprint) = snapshot_references();
    // The table is process-wide and append-only: tests running beside this one may record
    // callbacks in between, so a later table extends this one, and the same table has the
    // same fingerprint (an embedder records it before any install, so its table is fixed).
    let (later, again) = snapshot_references();
    assert!(later.len() >= references.len());
    for (first, second) in references.iter().zip(later) {
        assert_eq!(unsafe { first.pointer }, unsafe { second.pointer });
    }
    if later.len() == references.len() {
        assert_eq!(fingerprint, again, "the same table, the same fingerprint");
    } else {
        assert_ne!(fingerprint, again, "a longer table, another fingerprint");
    }
    assert!(references.len() >= blob.references.len());
    for (recorded, built) in references.iter().zip(blob.references) {
        assert_eq!(unsafe { recorded.pointer }, unsafe { built.pointer });
    }
    let params = v8::CreateParams::default()
        .snapshot_blob(v8::StartupData::from(saved))
        .external_references(Cow::Borrowed(references));
    let isolate = &mut v8::Isolate::new(params);
    let _snapshot_install = SnapshotInstallGuard::enable();
    {
        v8::scope!(let scope, isolate);
        let context =
            v8::Context::from_snapshot(scope, SNAPSHOT_WINDOW_CONTEXT, Default::default())
                .expect("the saved blob holds the window context");
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, "<b id=b>saved</b>");
        let code = v8::String::new(scope, "document.getElementById('b').textContent").unwrap();
        let text = v8::Script::compile(scope, code, None)
            .unwrap()
            .run(scope)
            .unwrap();
        assert_eq!(text.to_rust_string_lossy(scope), "saved");
    }
    reset();
}

/// A saved blob is keyed on the fingerprint, so it must change with the engine scripts the
/// blob holds, not only with the native callbacks: an embedder whose own build id does not
/// follow this crate (a path dependency) otherwise reran the engine scripts of an older
/// build from its saved blob.
#[test]
fn the_fingerprint_follows_the_engine_scripts() {
    crate::browser_env::tests::init_v8();
    let (_, fingerprint) = snapshot_references();
    let sources = startup_snapshot::engine_sources_hash();
    assert_ne!(
        sources,
        startup_snapshot::SOURCES_SEED,
        "the bootstrap's scripts are hashed"
    );
    let offsets = [1u64, 2, 3];
    assert_ne!(
        fingerprint_of(offsets.iter().copied(), sources),
        fingerprint_of(offsets.iter().copied(), sources ^ 1)
    );
    assert_eq!(
        fingerprint_of(offsets.iter().copied(), sources),
        fingerprint_of(offsets.iter().copied(), sources)
    );
    let _ = fingerprint;
}

#[test]
fn record_key_snapshot_data_is_consumed_once_and_local_survives_clear() {
    crate::browser_env::tests::init_v8();
    let blob = startup_snapshot::build().expect("every callback is registered");
    let params = v8::CreateParams::default()
        .snapshot_blob(blob.data)
        .external_references(Cow::Borrowed(blob.references));
    let isolate = &mut v8::Isolate::new(params);
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    collection_records::rehydrate(scope, collection_records::SNAPSHOT_DATA);
    let old_key = collection_records::key(scope).expect("snapshot supplied record key");
    let object = v8::Object::new(scope);
    let value = v8::Integer::new(scope, 17);
    assert!(collection_records::set(scope, object, value.into()));
    collection_records::clear(scope);
    scope.low_memory_notification();
    assert_eq!(
        object
            .get_private(scope, old_key)
            .unwrap()
            .int32_value(scope),
        Some(17)
    );
    collection_records::rehydrate(scope, collection_records::SNAPSHOT_DATA);
    assert!(
        collection_records::key(scope).is_none(),
        "snapshot data is handed out only once"
    );
    assert!(collection_records::get(scope, object).is_none());
}

#[test]
fn host_text_decoder_survives_snapshot_install() {
    fn prelude(scope: &mut v8::PinScope) {
        crate::browser_env::run_js_checked(
            scope,
            "globalThis.hostDecoder = class TextDecoder {}; globalThis.TextDecoder = hostDecoder;",
        );
    }
    crate::browser_env::tests::init_v8();
    let blob = snapshot_blob_with(prelude).expect("every callback is registered");
    let isolate = &mut v8::Isolate::new(blob.create_params());
    v8::scope!(let scope, isolate);
    let context =
        v8::Context::from_snapshot(scope, SNAPSHOT_WINDOW_CONTEXT, Default::default()).unwrap();
    let scope = &mut v8::ContextScope::new(scope, context);
    let _snapshot_install = SnapshotInstallGuard::enable();
    crate::browser_env::install_with_html_checked(scope, "<!doctype html><body>");
    let code = v8::String::new(scope, "TextDecoder === hostDecoder").unwrap();
    assert!(v8::Script::compile(scope, code, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .is_true());
    reset();
}

#[test]
fn host_capability_brand_survives_snapshot_and_crosses_into_fallback_realm() {
    fn prelude(scope: &mut v8::PinScope) {
        let source = v8::String::new(scope, r#"(() => {const states=new WeakMap();class HostBase {constructor(){states.set(this,true)}get firesTouchEvents(){if(!states.has(this))throw new TypeError('brand');return states.get(this)}};class HostCapabilities extends HostBase {};globalThis.InputDeviceCapabilities=HostCapabilities})()"#).unwrap();
        v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
    }
    crate::browser_env::tests::init_v8();
    SNAPSHOT_PATH_FOR_TEST.with(|on| on.set(true));
    let blob = snapshot_blob_with(prelude).expect("the snapshot builds");
    let isolate = &mut v8::Isolate::new(blob.create_params());
    v8::scope!(let scope,isolate);
    let host =
        v8::Context::from_snapshot(scope, SNAPSHOT_WINDOW_CONTEXT, Default::default()).unwrap();
    {
        let scope = &mut v8::ContextScope::new(scope, host);
        crate::browser_env::install_with_html_checked(scope, "<!doctype html><body>");
    }
    let fallback = v8::Context::new(scope, Default::default());
    fallback.set_security_token(host.get_security_token(scope));
    {
        let scope = &mut v8::ContextScope::new(scope, fallback);
        let source = v8::String::new(scope, "delete globalThis.InputDeviceCapabilities").unwrap();
        v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body>");
        let key = v8::String::new(scope, "host").unwrap();
        fallback
            .global(scope)
            .set(scope, key.into(), host.global(scope).into());
        let source=v8::String::new(scope,r#"(() => {const cap=new host.InputDeviceCapabilities();Object.setPrototypeOf(cap,null);return JSON.stringify([new CompositionEvent('x',{sourceCapabilities:cap}).sourceCapabilities===cap,new UIEvent('x',{sourceCapabilities:cap}).sourceCapabilities===cap,!('__nativeInputCapabilityBrand' in window),!('__captureInputCapabilityBrand' in window)])})()"#).unwrap();
        let result = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap()
            .to_rust_string_lossy(scope);
        assert_eq!(result, "[true,true,true,true]");
    }
    SNAPSHOT_PATH_FOR_TEST.with(|on| on.set(false));
    reset();
}
