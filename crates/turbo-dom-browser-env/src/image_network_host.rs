//! Host-facing bindings for the network image loader
//! (miaskiewicz/turbo-dom#673). turbo-surf installs its real HTTP-backed
//! loader via [`install_network_image_loader`]; tests install the in-repo
//! [`StubNetworkLoader`] through the same hook. [`run_image_load`] then
//! drives one request through [`follow_redirects`] end to end without
//! the caller owning the loader.
//!
//! The loader is held per-thread (the active isolate's thread, like the
//! `Tree` accessors). Replacing it mid-document is explicitly supported —
//! the host swaps a mock in for tests. The default is no loader, in which
//! case [`run_image_load`] returns `None` to signal "no host loader
//! registered" (not an error — the caller is expected to defer to the
//! regular synchronous admission path for `data:` / `blob:` URLs).
//!
//! This file does not reach for V8 — it is deliberately small so the
//! browser-env crate's lib surface exposes it in every feature, matching
//! [`blob_registry_host`](super::blob_registry_host).

use std::cell::RefCell;
use std::rc::Rc;

use turbo_dom_parser::rtdom::network_image::{
    follow_redirects, CancellationToken, ImageLoadRequest, ImageLoadResponse, LoadError,
    NetworkImageLoader,
};

thread_local! {
    /// The active loader for this thread, if any. `Rc<dyn T>` so the
    /// caller can share one loader across many `<img>` loads without
    /// taking the thread-local lock each time.
    static LOADER: RefCell<Option<Rc<dyn NetworkImageLoader>>> = const { RefCell::new(None) };
}

/// Install the host's loader. Replaces any prior loader for this thread.
pub fn install_network_image_loader(loader: Rc<dyn NetworkImageLoader>) {
    LOADER.with(|slot| {
        *slot.borrow_mut() = Some(loader);
    });
}

/// Drop the active loader. After this call [`run_image_load`] returns
/// `None`.
pub fn clear_network_image_loader() {
    LOADER.with(|slot| {
        *slot.borrow_mut() = None;
    });
}

/// Whether a loader is installed for this thread.
#[must_use]
pub fn has_network_image_loader() -> bool {
    LOADER.with(|slot| slot.borrow().is_some())
}

/// Drive `request` through [`follow_redirects`] against the installed
/// loader. Returns `None` when no loader is installed — the caller falls
/// back to the sync admission path. Otherwise returns the loader's final
/// result (a 2xx response or a [`LoadError`]).
#[must_use]
pub fn run_image_load(
    request: ImageLoadRequest,
    cancel: &CancellationToken,
) -> Option<Result<ImageLoadResponse, LoadError>> {
    let loader = LOADER.with(|slot| slot.borrow().clone())?;
    Some(follow_redirects(loader.as_ref(), request, cancel))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use turbo_dom_parser::rtdom::network_image::{
        build_request, CrossOriginMode, StubNetworkLoader,
    };

    use super::*;

    const TINY_PNG: &[u8] = &[
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90,
        0x77, 0x53, 0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x78, 0xDA, 0x63, 0x60,
        0x68, 0x60, 0x00, 0x00, 0x01, 0x04, 0x00, 0x81, 0x4E, 0x0B, 0x14, 0x09, 0x00, 0x00, 0x00,
        0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];

    #[test]
    fn install_run_clear_round_trip() {
        clear_network_image_loader();
        assert!(!has_network_image_loader());
        let mut stub = StubNetworkLoader::new();
        stub.insert(
            "https://example.test/a.png",
            200,
            "image/png",
            Arc::from(TINY_PNG.to_vec().into_boxed_slice()),
        );
        install_network_image_loader(Rc::new(stub));
        assert!(has_network_image_loader());
        let request = build_request(
            "https://example.test/a.png",
            "https://example.test",
            CrossOriginMode::None,
        );
        let cancel = CancellationToken::new();
        let outcome = run_image_load(request, &cancel).expect("loader installed");
        let response = outcome.expect("load succeeded");
        assert_eq!(response.status, 200);
        clear_network_image_loader();
        assert!(!has_network_image_loader());
        let request2 = build_request(
            "https://example.test/a.png",
            "https://example.test",
            CrossOriginMode::None,
        );
        assert!(run_image_load(request2, &CancellationToken::new()).is_none());
    }
}
