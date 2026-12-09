//! Test-only Istanbul bridge; production installs always use the original bytes.
use super::*;

pub(super) fn instrumented(source: &str) -> Option<String> {
    let directory = std::env::var_os("TURBO_DOM_JS_COVERAGE_DIR")?;
    for (name, original) in [
        (
            "cssom_view_fallback.js",
            include_str!("cssom_view_fallback.js"),
        ),
        ("visual_viewport.js", include_str!("visual_viewport.js")),
        ("svg_geometry.js", include_str!("svg_geometry.js")),
        ("dom_traversal.js", include_str!("dom_traversal.js")),
        ("html_reflections.js", include_str!("html_reflections.js")),
        ("html_tables.js", include_str!("html_tables.js")),
        ("browser_env.js", include_str!("browser_env.js")),
        ("document_basics.js", include_str!("document_basics.js")),
        ("chrome158_surface.js", include_str!("chrome158_surface.js")),
        ("platform_globals.js", include_str!("platform_globals.js")),
        ("observers.js", include_str!("observers.js")),
        ("sanitizer.js", include_str!("sanitizer.js")),
    ] {
        if source == original {
            return Some(
                std::fs::read_to_string(std::path::Path::new(&directory).join(name))
                    .expect("instrumented source"),
            );
        }
    }
    None
}
pub(super) fn save(scope: &mut v8::PinScope) {
    let Some(directory) = std::env::var_os("TURBO_DOM_JS_COVERAGE_DIR") else {
        return;
    };
    let global = scope.get_current_context().global(scope);
    let name = v8::String::new(scope, "__coverage__").unwrap();
    let data = global.get(scope, name.into()).unwrap();
    let json = v8::json::stringify(scope, data)
        .unwrap()
        .to_rust_string_lossy(scope);
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path =
        std::path::Path::new(&directory).join(format!("coverage-{}-{id}.json", std::process::id()));
    std::fs::write(path, json).unwrap();
}
