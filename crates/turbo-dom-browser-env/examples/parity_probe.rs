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
            Ingress::Html("<!doctype html><html><head></head><body>probe</body></html>".into()),
        ),
        Some("--wpt-xml-clone-http") => (
            true,
            Ingress::Html("<!doctype html><body>probe</body>".into()),
        ),
        Some("--wpt-html") => (
            false,
            Ingress::Html(std::fs::read_to_string(
                fixture.ok_or("pass WPT fixture path")?,
            )?),
        ),
        // Top-level XML document ingress for XHTML / SVG / XML fixtures. Routes
        // through browser_env::install_independent_xml, the same entry the
        // host uses for same-origin XML page loads; content type and encoding
        // ride through from the runner (which sniffs from the URL extension).
        Some("--wpt-xml") => {
            let source = std::fs::read_to_string(fixture.ok_or("pass WPT fixture path (arg 3)")?)?;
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
        // Install a BRIDGED setTimeout on globalThis BEFORE the probe runs,
        // then capture it as the private popover/details-toggle/dialog
        // scheduler. The bridge looks up `__parityHostSetTimeout` at call
        // time, so when the probe's async pump installs its own fake-time
        // queue there, scheduled trusted toggle/popover tasks land in the
        // same TIMERS the pump drains — without the capture racing with
        // V8's microtask auto-run between Script::run and the capture call.
        {
            let global = scope.get_current_context().global(scope);
            let bridge = v8::Function::builder(
                |scope: &mut v8::PinScope,
                 args: v8::FunctionCallbackArguments,
                 mut rv: v8::ReturnValue| {
                    let global = scope.get_current_context().global(scope);
                    let key = v8::String::new(scope, "__parityHostSetTimeout").unwrap();
                    let Some(actual) = global
                        .get(scope, key.into())
                        .and_then(|v| v8::Local::<v8::Function>::try_from(v).ok())
                    else {
                        return;
                    };
                    let receiver = v8::undefined(scope);
                    let argv: Vec<_> = (0..args.length()).map(|i| args.get(i)).collect();
                    if let Some(result) = actual.call(scope, receiver.into(), &argv) {
                        rv.set(result);
                    }
                },
            )
            .build(scope)
            .ok_or("bridged setTimeout builder")?;
            let name = v8::String::new(scope, "setTimeout").unwrap();
            global.set(scope, name.into(), bridge.into());
        }
        browser_env::capture_popover_scheduler(scope);
        // Install a document-level hyperlink navigation default for anchor /
        // area activation. The V8 host has no navigation controller, so
        // without this a click on a connected <a href> or <area href> never
        // writes location.hash or fires a hashchange event — the WPT
        // activation-behavior test's anchor/area target cases rely on both.
        // Runs at window-level BUBBLE phase so every user listener has run
        // and had a chance to preventDefault() first.
        let hyperlink_setup = v8::String::new(
            scope,
            r#"(() => {
              function fireHash(oldURL, newURL) {
                try {
                  const E = globalThis.HashChangeEvent || globalThis.Event;
                  const ev = E === globalThis.HashChangeEvent
                    ? new E('hashchange', { oldURL, newURL })
                    : Object.assign(new E('hashchange'), { oldURL, newURL });
                  globalThis.dispatchEvent(ev);
                } catch (_) {}
              }
              // https://dom.spec.whatwg.org/#eventtarget-activation-behavior:
              // the FIRST element on the click path with activation behavior
              // wins; every ancestor's is skipped. Only run the hyperlink
              // navigation when the anchor / area itself is that first
              // element (i.e. no activation-eligible descendant between
              // event.target and the anchor).
              function activates(node) {
                if (!node || node.namespaceURI !== 'http://www.w3.org/1999/xhtml') return false;
                const n = node.localName;
                if (n === 'button' || n === 'input' || n === 'label' || n === 'summary') return true;
                return (n === 'a' || n === 'area') && node.hasAttribute('href');
              }
              function run(event) {
                if (event.defaultPrevented) return;
                let node = event.target;
                while (node && node.nodeType === 1) {
                  if (activates(node)) break;
                  node = node.parentNode;
                }
                if (!node || !node.hasAttribute) return;
                const n = node.localName;
                if (n !== 'a' && n !== 'area') return;
                const href = node.getAttribute('href');
                if (!href) return;
                let next;
                try { next = new URL(href, document.baseURI || 'about:blank'); } catch (_) { return; }
                const current = (() => { try { return new URL(location.href); } catch (_) { return null; } })();
                if (!current) return;
                if (next.href === current.href) return;
                const sameDocument = next.origin === current.origin && next.pathname === current.pathname && next.search === current.search;
                if (!sameDocument) return;
                const oldURL = current.href;
                try { location.hash = next.hash || ''; } catch (_) {}
                if (next.hash !== current.hash) fireHash(oldURL, next.href);
              }
              window.addEventListener('click', run, false);
            })();"#,
        )
        .ok_or("hyperlink setup string")?;
        v8::Script::compile(scope, hyperlink_setup, None)
            .and_then(|s| s.run(scope))
            .ok_or("hyperlink setup failed")?;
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
