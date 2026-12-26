//! Test-only Istanbul bridge; production installs always use the original bytes.
use super::*;
use std::cell::Cell;

thread_local! { static PRIVATE_UNIT_HOOKS: Cell<bool> = const { Cell::new(false) }; }

pub(super) fn check_private_install(
    scope: &mut v8::PinScope,
    exception: Option<v8::Local<v8::Value>>,
) {
    if PRIVATE_UNIT_HOOKS.with(Cell::get) {
        if let Some(error) = exception {
            let object = error.to_object(scope).unwrap();
            let stack = get_prop(scope, object, "stack").unwrap();
            panic!(
                "private helper install: {}",
                stack.to_rust_string_lossy(scope)
            );
        }
    }
}

pub(super) fn with_private_unit_hooks(f: impl FnOnce()) {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            PRIVATE_UNIT_HOOKS.with(|flag| flag.set(self.0));
        }
    }
    let _restore = Restore(PRIVATE_UNIT_HOOKS.with(|flag| flag.replace(true)));
    f();
}

pub(super) fn instrumented(source: &str) -> Option<String> {
    let directory = std::env::var_os("TURBO_DOM_JS_COVERAGE_DIR");
    for (name, original) in [
        ("element_tokens.js", include_str!("element_tokens.js")),
        (
            "cssom_view_fallback.js",
            include_str!("cssom_view_fallback.js"),
        ),
        ("visual_viewport.js", include_str!("visual_viewport.js")),
        ("html_media.js", include_str!("html_media.js")),
        ("offscreen_canvas.js", include_str!("offscreen_canvas.js")),
        ("image_bitmap.js", include_str!("image_bitmap.js")),
        ("video_frame.js", include_str!("video_frame.js")),
        ("screen.js", include_str!("screen.js")),
        ("svg_geometry.js", include_str!("svg_geometry.js")),
        ("svg_lengths.js", include_str!("svg_lengths.js")),
        ("svg_smil.js", include_str!("svg_smil.js")),
        ("svg_matrix.js", include_str!("svg_matrix.js")),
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
            let instrumented = directory.as_ref().map(|directory| {
                std::fs::read_to_string(std::path::Path::new(directory).join(name))
                    .expect("instrumented source")
            });
            let hooks = match name {
                "browser_env.js" => Some(include_str!("browser_env_unit_hooks.js")),
                "chrome158_surface.js" => Some(include_str!("chrome158_surface_unit_hooks.js")),
                _ => None,
            };
            if let Some(hooks) = hooks.filter(|_| PRIVATE_UNIT_HOOKS.with(Cell::get)) {
                let mut code = instrumented.unwrap_or_else(|| source.to_owned());
                let end = code.rfind("})();").expect("outer engine closure");
                code.insert_str(end, hooks);
                return Some(code);
            }
            return instrumented;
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
