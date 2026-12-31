//! Host-facing API for the per-document `blob:` URL registry
//! (miaskiewicz/turbo-dom#673). turbo-surf calls [`register_blob`] when it
//! mints a new blob URL for the page and [`revoke_blob`] when it drops one;
//! the engine's image layer looks up `blob:ORIGIN/UUID` through the registry
//! it owns on the active document's [`Tree`].
//!
//! The functions borrow the thread-local DOM the active isolate hooks into
//! (see [`super::with_tree`] / [`super::with_tree_mut`]). They return
//! `Some(_)` when a document is installed and `None` otherwise — a pre-install
//! call is a host bug the registry tolerates by refusing the write.

use std::sync::Arc;

use turbo_dom_parser::rtdom::blob_registry::{BlobEntry, BlobError};

use super::{with_tree, with_tree_mut};

/// Register a `blob:` URL for the active document: `uuid` is the identifier
/// the host minted for this blob (the `createObjectURL` return value's
/// `/UUID` tail), `origin` is the document's own serialized origin
/// (`"https://example.com"`) and `mime` / `bytes` are the blob's headers +
/// payload the host owns. Returns `None` when no document is installed, and
/// a [`BlobError`] when the registry refuses the write (empty / malformed
/// input, duplicate UUID, over-budget).
pub fn register_blob(
    uuid: &str,
    origin: &str,
    mime: &str,
    bytes: Arc<[u8]>,
) -> Option<Result<(), BlobError>> {
    with_tree_mut(|tree| tree.blob_registry_mut().register(uuid, origin, mime, bytes))
}

/// Drop the entry for `uuid`. Returns `None` when no document is installed,
/// `Some(true)` when an entry was removed, `Some(false)` when the UUID was
/// not registered.
pub fn revoke_blob(uuid: &str) -> Option<bool> {
    with_tree_mut(|tree| tree.blob_registry_mut().revoke(uuid))
}

/// Shape returned to a host that wants to inspect a registration (for
/// tests). Returns `None` when no document is installed, the URL does not
/// parse as `blob:ORIGIN/UUID`, the UUID is unknown or the URL's origin
/// does not match the entry's origin.
#[must_use]
pub fn lookup_blob(url: &str) -> Option<BlobView> {
    with_tree(|tree| {
        tree.blob_registry()
            .lookup(url)
            .map(|entry: &BlobEntry| BlobView {
                mime: entry.mime.clone(),
                bytes: entry.bytes.clone(),
                origin: entry.origin.clone(),
            })
    })
    .flatten()
}

/// A lookup result for host / test code: the mime type, the shared bytes and
/// the registered origin. The `Arc<[u8]>` is shared with the registry's own
/// entry, so clones are cheap.
#[derive(Debug, Clone)]
pub struct BlobView {
    pub mime: String,
    pub bytes: Arc<[u8]>,
    pub origin: String,
}

/// How many blob entries the active document holds, or `None` when no
/// document is installed.
#[must_use]
pub fn blob_registry_len() -> Option<usize> {
    with_tree(|tree| tree.blob_registry().len())
}

/// The sum of registered blob sizes, in bytes, or `None` when no document is
/// installed.
#[must_use]
pub fn blob_registry_total_bytes() -> Option<usize> {
    with_tree(|tree| tree.blob_registry().total_bytes())
}

/// Clear every entry for the active document. Used by the host on teardown.
/// Returns `None` when no document is installed.
pub fn clear_blob_registry() -> Option<()> {
    with_tree_mut(|tree| tree.blob_registry_mut().clear())
}
