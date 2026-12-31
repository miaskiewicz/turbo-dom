//! Run an async JSON probe on the real binding for paired Chrome audits.
//! The supplied stream stand-in only schedules sink calls; this is not a
//! conformance test of the embedder's Web Streams implementation.
use turbo_dom_browser_env::browser_env;

mod wpt_conformance;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let conformance = wpt_conformance::selected()?;
    let path = std::env::args()
        .nth(1)
        .ok_or("pass a JavaScript probe path")?;
    let probe = std::fs::read_to_string(path)?;
    let fixture = std::env::args().nth(3);
    enum Ingress {
        Html(String),
        Xml {
            source: String,
            content_type: String,
            encoding: String,
        },
    }
    let (url_setup, ingress) = match std::env::args().nth(2).as_deref() {
        None => (
            false,
            Ingress::Html(
                "<!doctype html><html><head></head><body>probe</body></html>".into(),
            ),
        ),
        Some("--wpt-xml-clone-http") => (true, Ingress::Html("<!doctype html><body>probe</body>".into())),
        Some("--wpt-html") => (
            false,
            Ingress::Html(std::fs::read_to_string(fixture.ok_or("pass WPT fixture path")?)?),
        ),
        // Top-level XML document ingress for XHTML / SVG / XML fixtures. Routes
        // through browser_env::install_independent_xml, the same entry the
        // host uses for same-origin XML page loads; content type and encoding
        // ride through from the runner (which sniffs from the URL extension).
        Some("--wpt-xml") => {
            let source =
                std::fs::read_to_string(fixture.ok_or("pass WPT fixture path (arg 3)")?)?;
            let content_type = std::env::args()
                .nth(4)
                .ok_or("pass XML content type (arg 4)")?;
            let encoding = std::env::args().nth(5).unwrap_or_else(|| "utf-8".into());
            (
                false,
                Ingress::Xml {
                    source,
                    content_type,
                    encoding,
                },
            )
        }
        Some(_) => return Err("unknown parity probe option".into()),
    };
    let platform = v8::new_default_platform(0, false).make_shared();
    v8::V8::initialize_platform(platform);
    v8::V8::initialize();
    eprintln!(
        "turbo-dom {}, V8 {}",
        env!("CARGO_PKG_VERSION"),
        v8::V8::get_version()
    );
    let isolate = &mut v8::Isolate::new(Default::default());
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        browser_env::set_dom_conformance(scope, conformance);
        match &ingress {
            Ingress::Html(html) => browser_env::install_independent_html(scope, html),
            Ingress::Xml {
                source,
                content_type,
                encoding,
            } => {
                browser_env::install_independent_xml(scope, source, content_type, encoding)
                    .map_err(|error| format!("install_independent_xml: {error}"))?;
            }
        }
        v8::tc_scope!(let scope, scope);
        let setup = v8::String::new(scope, include_str!("parity_stream_standins.js")).unwrap();
        v8::Script::compile(scope, setup, None)
            .and_then(|code| code.run(scope))
            .ok_or("stand-in setup failed")?;
        browser_env::install_chrome158_surface(scope);
        let namespace = browser_env::engine_namespace(scope).ok_or("engine namespace missing")?;
        let key = v8::String::new(scope, "__parityEngine").unwrap();
        let global = scope.get_current_context().global(scope);
        global.set(scope, key.into(), namespace.into());
        if url_setup {
            let setup = v8::String::new(scope, r#"(()=>{
              const ns=__parityEngine;
              if(typeof ns.seedNativeFrameLocation!=="function") throw Error("URL seed missing");
              ns.seedNativeFrameLocation(document,new URL("http://wpt.test/dom/nodes/Document-cloneNode-base-url-xml.window.html"));
              if(document.URL!=="http://wpt.test/dom/nodes/Document-cloneNode-base-url-xml.window.html" || location.href!==document.URL) throw Error("URL seed failed");
            })()"#).ok_or("URL seed source too long")?;
            v8::Script::compile(scope, setup, None)
                .and_then(|code| code.run(scope))
                .ok_or("URL seed setup failed")?;
        }
        let css = v8::String::new(scope, "((ns)=>{delete globalThis.__parityEngine;globalThis.CSS={supports(...args){return args.length>1?ns.cssSupportsProperty(args[0],args[1]):ns.cssSupports(args[0]);}}})(__parityEngine)").unwrap();
        v8::Script::compile(scope, css, None)
            .and_then(|code| code.run(scope))
            .ok_or("CSS setup failed")?;
        wpt_conformance::attest(scope, conformance)?;
        let source = v8::String::new(scope, &probe).ok_or("probe exceeds V8 string limit")?;
        let value = v8::Script::compile(scope, source, None).and_then(|code| code.run(scope));
        let value = value.ok_or_else(|| {
            scope
                .exception()
                .map(|e| e.to_rust_string_lossy(scope))
                .unwrap_or_else(|| "probe terminated".into())
        })?;
        let promise = v8::Local::<v8::Promise>::try_from(value)
            .map_err(|_| "probe must return a promise of JSON")?;
        for _ in 0..10_000 {
            if promise.state() != v8::PromiseState::Pending {
                break;
            }
            scope.perform_microtask_checkpoint();
        }
        let result = promise.result(scope).to_rust_string_lossy(scope);
        if promise.state() != v8::PromiseState::Fulfilled {
            return Err(result.into());
        }
        println!("{result}");
        browser_env::reset();
    }
    Ok(())
}
