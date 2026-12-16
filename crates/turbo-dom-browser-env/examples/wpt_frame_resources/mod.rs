//! Frozen same-origin response bodies supplied by the WPT worker before guest code.
#[cfg(feature = "host-internals")]
use sha2::{Digest, Sha256};
#[cfg(feature = "host-internals")]
use std::{cell::RefCell, collections::BTreeMap};
#[cfg(feature = "host-internals")]
use turbo_dom_browser_env::host_internals::{set_frame_document_loader, FrameDocument};

#[cfg(feature = "host-internals")]
struct Resource {
    source: String,
    mime: String,
    sha256: String,
}
#[cfg(feature = "host-internals")]
thread_local! {
    static RESOURCES: RefCell<(String, BTreeMap<String, Resource>)> = const { RefCell::new((String::new(), BTreeMap::new())) };
}
#[cfg(feature = "host-internals")]
fn load(request: &str) -> Option<FrameDocument> {
    let url = url::Url::parse(request).ok()?;
    RESOURCES.with(|resources| {
        let resources = resources.borrow();
        if url.origin().ascii_serialization() != resources.0 || url.query().is_some() { return None; }
        let response = resources.1.get(url.path())?;
        eprintln!("turbo-dom-wpt-frame-resource:{}",serde_json::json!({"url":request,"mimeType":response.mime,"sha256":response.sha256,"bytes":response.source.len()}));
        Some(FrameDocument { source: response.source.clone(), mime_type: response.mime.clone(), encoding: "utf-8".into() })
    })
}
pub fn install(context: v8::Local<v8::Context>) -> Result<(), Box<dyn std::error::Error>> {
    let Some(path) = std::env::var_os("TURBO_DOM_WPT_FRAME_RESOURCES_PATH") else {
        return Ok(());
    };
    #[cfg(not(feature = "host-internals"))]
    {
        let _ = (context, path);
        Err("Frame response host requires host-internals".into())
    }
    #[cfg(feature = "host-internals")]
    {
        let frozen: serde_json::Value = serde_json::from_slice(&std::fs::read(path)?)?;
        let root = frozen["documentUrl"]
            .as_str()
            .ok_or("frame host document URL missing")?;
        if std::env::var("TURBO_DOM_WPT_DOCUMENT_URL").ok().as_deref() != Some(root) {
            return Err("frame host document URL mismatch".into());
        }
        let root = url::Url::parse(root)?;
        if !matches!(root.scheme(), "http" | "https") {
            return Err("frame host origin unsupported".into());
        }
        let mut responses = BTreeMap::new();
        for (path, entry) in frozen["resources"]
            .as_object()
            .ok_or("frame resources missing")?
        {
            if !path.starts_with('/') || path.contains('?') || path.contains('#') {
                return Err("invalid frozen frame path".into());
            }
            let source = entry["source"]
                .as_str()
                .ok_or("frame body missing")?
                .to_owned();
            let mime = entry["mimeType"]
                .as_str()
                .ok_or("frame MIME missing")?
                .to_owned();
            if !matches!(
                mime.as_str(),
                "text/html" | "application/xml" | "application/xhtml+xml" | "image/svg+xml"
            ) {
                return Err("frame MIME unsupported".into());
            }
            let hash = format!("{:x}", Sha256::digest(source.as_bytes()));
            if entry["sha256"].as_str() != Some(hash.as_str()) {
                return Err("frozen frame hash mismatch".into());
            }
            responses.insert(
                path.clone(),
                Resource {
                    source,
                    mime,
                    sha256: hash,
                },
            );
        }
        RESOURCES.with(|resources| {
            *resources.borrow_mut() = (root.origin().ascii_serialization(), responses)
        });
        set_frame_document_loader(context, Some(load));
        Ok(())
    }
}
