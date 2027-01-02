//! turbo-dom-browser-env: the native browser environment over turbo-dom.
//!
//! [`browser_env`] binds turbo-dom's pure-Rust DOM (`turbo_dom::rtdom::Tree`) to
//! V8 through native callbacks: `window`, `document`, nodes, CSSOM, forms,
//! events, ranges, custom elements and the rest of the browser surface, with no
//! JavaScript DOM implementation. One native document lives per V8 context.
//!
//! - Test runners (turbo-test) call [`browser_env::install`] per test file.
//!   Hold [`browser_env::activate_isolate`]'s guard around each synchronous
//!   operation or Future poll that enters an existing isolate, including reuse
//!   and teardown. Drop the guard before exiting the isolate or yielding.
//!   Native Tree borrows within the guarded operation are allowed, but must end
//!   before guard drop. Do not activate, switch or reset isolates while such a
//!   borrow is active. Call
//!   [`browser_env::reset_isolate`] for the target isolate while it is still live
//!   when clearing its native state. An unscoped late reset cannot select the
//!   intended isolate after disposal.
//! - Page renderers (turbo-surf) seed fetched documents
//!   ([`browser_env::install_html`], `install_independent_*`), serialize them
//!   back ([`browser_env::document_html`]), and use the doc-hidden
//!   `host_internals` module (feature `host-internals`) for native layout.
//! - [`css_snapshot`] is the JSON contract of the private CSS export.
//! - [`css_values`] re-exports turbo-dom's shared `zoom` grammar.
//! - `test_support` (feature `test-support`) exposes the probe/control data of
//!   the binding's Chrome-parity tests as constants.
//!
//! See the crate README for the feature matrix.

// The binding moved here from turbo-test, which compiled it without lint gates,
// and turbo-surf's copy carried the same two allows on its adapter. Keeping them
// crate-wide makes the move behaviour- and diff-neutral; tightening lints is a
// follow-up that should not ride along with the move. Page-facing callbacks
// keep deliberately unused parameters and test-only helpers, so `unused` stays
// allowed; clippy's default groups are allowed for the same reason.
#![allow(unused, clippy::all)]

/// Register a native callback of V8 callback type `$ty` as an external reference
/// (turbo-dom#249, `browser_env::external_refs`) and pass it on unchanged.
macro_rules! ext {
    ($ty:ident, $f:expr) => {
        $crate::browser_env::external_refs::record::<v8::$ty, _>($f)
    };
}

pub mod browser_env;
pub mod css_snapshot;
pub mod frame_census_host;
pub mod image_srcset;
#[cfg(feature = "native-entry-profile")]
pub mod native_entry_profile;
pub mod timezone;

pub use turbo_dom_parser::rtdom::css_values;

/// Worker scope install (turbo-dom#385, for turbo-surf #203). See
/// [`browser_env::install_worker_global_scope`] for the full surface and
/// [`browser_env::mark_worker_context`] for the per-context opt-out slot.
pub use browser_env::{
    blob_registry_len, blob_registry_total_bytes, clear_blob_registry, clear_network_image_loader,
    dispatch_worker_message, engine_task_scope, has_network_image_loader,
    install_chrome158_surface, install_network_image_loader, install_worker_global_scope,
    lookup_blob, mark_worker_context, register_blob, revoke_blob, run_image_load,
    set_dom_conformance, set_worker_close_hook, set_worker_import_scripts_hook,
    set_worker_post_message_hook, BlobView, DomConformance, WindowAlreadyInstalled,
};

#[cfg(feature = "host-internals")]
#[doc(hidden)]
pub use browser_env::host_internals;
#[cfg(feature = "test-support")]
pub use browser_env::test_support;
/// Chrome-parity byte-exact PNG decode helper. Re-exposes the internal
/// `__imagePngNative` bridge on `globalThis` for Chrome 158 fixtures that
/// need the decoder's straight-alpha output without a canvas premul
/// round-trip (tests/png_rgba16_partial_alpha_chrome.rs). Test-only.
#[cfg(feature = "test-support")]
pub use browser_env::image_png::install_test_native as install_image_png_test_native;

/// Animated WebP container decode (turbo-dom#673, animated WebP slice).
/// Re-exports `image_webp_anim::{decode_animated_webp, AnimatedWebpFrames,
/// WebpFrame, WebpBlend, WebpDispose, WebpError}` so embedders (turbo-test,
/// turbo-surf) can read per-frame RGBA + container metadata without walking
/// into `browser_env`'s module tree.
pub use browser_env::image_webp_anim;
