//! turbo-dom's opt-in **Chrome-158 surface profile** (miaskiewicz/turbo-dom#618): the
//! Chrome-158-new DOM/canvas members that extend three core prototypes. An embedder installs it
//! after the base binding; the default build never calls it and stays byte-for-byte Chrome 156
//! (the committed `key_order_chrome156.json` still governs the default prototypes).
//!
//! The surface itself lives in `chrome158_surface.js`; this module runs it and layers the Chrome-158
//! prototype key order over the base via [`key_order::set_profile_overlay`]. Every member's shape and
//! behavior is pinned to real branded Chrome 158.0.8127.108 in `chrome158_surface_chrome158.json`
//! (captured by `chrome158_surface_probe.js`), asserted in `chrome158_surface_tests.rs`.
use super::*;
#[path = "fragment_stream.rs"]
pub(super) mod fragment_stream;

/// Expose the Chrome-158-new DOM/canvas surface in the current realm:
/// - `Element.prototype`: the imperative/streaming `*HTML` family — the positional
///   `append`/`prepend`/`before`/`after`/`replaceWith` parse-and-insert mutators (a safe sanitizing
///   form and an `*Unsafe` form each) and their `stream*` counterparts, which return a
///   `WritableStream`;
/// - `ShadowRoot.prototype`: the `append`/`prepend` subset (and their `stream*` forms);
/// - `HTMLCanvasElement.prototype`: the HTML-in-canvas element-image/paint members
///   (`captureElementImage`, `requestPaint`, `content`, `onpaint`, …);
///
/// plus the Chrome-158 prototype key order for those three interfaces.
///
/// Run this **after** the base binding install (it extends prototypes the base creates and reuses
/// the base `setHTML`/`setHTMLUnsafe` sinks). The mutators are fully self-contained; the `stream*`
/// members use the ambient `WritableStream` and `getElementTransform` the ambient `DOMMatrix`, which
/// the embedder supplies (as the base already does for `DOMMatrix` via `typed_om.js`). When the
/// embedder defers the key order ([`defer_key_order`]/[`finish_key_order`]), the overlay is applied
/// by its `finish`; otherwise it takes effect immediately.
pub fn install_chrome158_surface(scope: &mut v8::PinScope) {
    let global = scope.get_current_context().global(scope);
    bind_method(
        scope,
        global,
        "__fragmentStreamNative",
        fragment_stream::native,
    );
    run_js(scope, include_str!("chrome158_surface.js"));
    key_order::set_profile_overlay(scope, include_str!("key_order_deep_chrome158.json"));
    key_order::installed(scope);
}
