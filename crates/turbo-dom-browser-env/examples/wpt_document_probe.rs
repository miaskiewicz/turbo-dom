//! Run a synchronous WPT probe against an explicitly supplied HTML fixture.
//! The supplied stream stand-in only schedules sink calls; this is not a
//! conformance test of the embedder's Web Streams implementation.
use turbo_dom_browser_env::browser_env;

fn decode_xml(bytes: &[u8]) -> Result<(String, &'static str), Box<dyn std::error::Error>> {
    let bom = encoding_rs::Encoding::for_bom(bytes).map(|(encoding, _)| encoding);
    let detected = if bytes.starts_with(&[0, b'<', 0, b'?']) {
        Some(encoding_rs::UTF_16BE)
    } else if bytes.starts_with(&[b'<', 0, b'?', 0]) {
        Some(encoding_rs::UTF_16LE)
    } else {
        None
    };
    let preliminary = bom.or(detected).unwrap_or(encoding_rs::UTF_8);
    let (head, _, _) = preliminary.decode(bytes);
    let declared = head
        .strip_prefix("<?xml")
        .and_then(|head| head.split_once("?>").map(|v| v.0))
        .and_then(|head| {
            let (_, tail) = head.split_once("encoding")?;
            let tail = tail.trim_start().strip_prefix('=')?.trim_start();
            let quote = tail.chars().next()?;
            if quote != '\"' && quote != '\'' {
                return None;
            }
            tail[1..].split_once(quote).map(|v| v.0)
        });
    let codec = match (bom.or(detected), declared) {
        (Some(codec), _) => codec,
        (None, Some(label)) => {
            encoding_rs::Encoding::for_label(label.as_bytes()).ok_or("unsupported XML encoding")?
        }
        (None, None) => encoding_rs::UTF_8,
    };
    let (text, _, errors) = codec.decode(bytes);
    if errors {
        return Err("invalid XML encoded bytes".into());
    }
    Ok((text.into_owned(), codec.name()))
}

mod wpt_conformance;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let conformance = wpt_conformance::selected()?;
    let path = std::env::args()
        .nth(1)
        .ok_or("pass a JavaScript probe path")?;
    let probe = std::fs::read_to_string(path)?;
    let html_path = std::env::args().nth(2).ok_or("pass an HTML fixture path")?;
    let bytes = std::fs::read(&html_path)?;
    let mode = std::env::args().nth(3);
    let xml = mode.as_deref().is_some_and(|mode| {
        matches!(
            mode,
            "application/xml" | "application/xhtml+xml" | "image/svg+xml"
        )
    });
    let (document, encoding) = if xml {
        decode_xml(&bytes)?
    } else {
        (String::from_utf8(bytes)?, "UTF-8")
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
        if xml {
            if !browser_env::install_independent_xml(
                scope,
                &document,
                mode.as_deref().unwrap(),
                encoding,
            )? {
                return Err("ill-formed XML fixture".into());
            }
        } else {
            browser_env::install_independent_html(scope, &document);
        }
        if mode.as_deref() == Some("--experimental-file-host") {
            if !browser_env::install_blob_file_form_data_host(scope) {
                return Err("experimental File host setup failed".into());
            }
            eprintln!("turbo-dom-wpt-experimental-file-host-v1");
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

#[cfg(test)]
mod tests {
    use super::decode_xml;
    #[test]
    fn xml_bytes_follow_declared_encoding_and_bom() {
        let source = b"<?xml version='1.0' encoding='windows-1252'?><x>\x80</x>";
        let (text, encoding) = decode_xml(source).unwrap();
        assert_eq!(encoding, "windows-1252");
        assert!(text.contains('€'));
        let mut utf16 = vec![0xff, 0xfe];
        for unit in "<x>é</x>".encode_utf16() {
            utf16.extend(unit.to_le_bytes());
        }
        let (text, encoding) = decode_xml(&utf16).unwrap();
        assert_eq!((text.as_str(), encoding), ("<x>é</x>", "UTF-16LE"));
        assert!(decode_xml(b"<?xml version='1.0' encoding='bogus'?><x/>").is_err());
        assert!(decode_xml(b"<x>\xff</x>").is_err());
    }
}
