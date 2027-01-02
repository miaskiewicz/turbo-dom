//! Host-attested blob registry for `blob:` URL image sources
//! (miaskiewicz/turbo-dom#673). The host (turbo-surf) owns the bytes of every
//! `Blob` / `File` / `MediaSource` the page creates; the registry maps a
//! `blob:ORIGIN/UUID` URL to those bytes so a `<canvas>.drawImage(img)` with
//! `img.src = blob:...` can decode without a network fetch or a
//! `URL.createObjectURL` JS reimplementation.
//!
//! **Scope: the lookup path only.** This module does not model
//! `URL.createObjectURL` JS semantics (a `createObjectURL` return value is a
//! fresh UUID the host mints, not a value JS computes), nor does it mint,
//! revoke or keep-alive blob bytes — the host does. The registry is a
//! read-mostly table: the host calls [`register`](BlobRegistry::register)
//! before exposing the URL to the page and [`revoke`](BlobRegistry::revoke)
//! when it drops the URL; between the two, the layout image layer looks up
//! the UUID through [`lookup`](BlobRegistry::lookup).
//!
//! **Cross-origin:** every entry carries the originating document's `origin`
//! (same-origin policy, HTML §5.5). [`lookup`](BlobRegistry::lookup) parses
//! the URL's own `blob:ORIGIN/UUID` form and only returns an entry when the
//! URL's origin matches the entry's. A URL whose origin does not match an
//! entry's registration returns `None` the same as an unregistered UUID,
//! matching the opaque-origin failure Chrome 158 shows when `<img>` is served
//! a cross-origin blob URL.
//!
//! **Budgets:** per-blob 32 MiB, total 128 MiB. Over either, `register`
//! returns a budget error and no entry is added. A revoked UUID frees both.
//! The limits match turbo-surf's own in-flight blob cap; surpassing it is a
//! host bug, not something the engine recovers from silently.

use std::sync::Arc;

use rustc_hash::FxHashMap;

/// A `blob:` URL registration error.
///
/// See [`BlobRegistry::register`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlobError {
    /// The UUID / origin / MIME is empty or contains ASCII control characters.
    InvalidArgument,
    /// This UUID is already registered. The host must `revoke` before
    /// re-using a UUID (`URL.createObjectURL` is supposed to mint a fresh
    /// UUID every call, but the registry rejects a collision defensively).
    Duplicate,
    /// The blob is larger than [`BlobRegistry::MAX_PER_BLOB`].
    OverSizeLimit,
    /// Adding the blob would push the registry past [`BlobRegistry::MAX_TOTAL`].
    OverTotalLimit,
}

/// One blob entry: the mime type, the shared bytes, and the origin that
/// registered it. See [`BlobRegistry::register`] for the lookup contract
/// `origin` enters: a `blob:ORIGIN/UUID` URL only resolves to this entry
/// when the URL's own origin string matches `origin` byte-for-byte (same-
/// origin policy, HTML §5.5).
#[derive(Debug, Clone)]
pub struct BlobEntry {
    /// The entry's MIME type (lowercased ASCII). Empty is kept as an empty
    /// string (Chrome 158 treats `new Blob([bytes])` as `type = ""`, which
    /// `drawImage` then refuses).
    pub mime: String,
    /// Shared bytes — `Arc<[u8]>` so the registry hands out a cheap clone to
    /// the layout image layer without copying the payload.
    pub bytes: Arc<[u8]>,
    /// The origin that registered the blob (`"https://example.com"`): a
    /// scheme, host and optional port, as the host serializes it. See
    /// [`BlobEntry`]'s own doc comment for the same-origin lookup contract.
    pub origin: String,
}

/// A parsed `blob:ORIGIN/UUID` URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlobUrl<'a> {
    pub origin: &'a str,
    pub uuid: &'a str,
}

impl<'a> BlobUrl<'a> {
    /// Parse `blob:ORIGIN/UUID`. The scheme is case-insensitive (`BLOB:` is
    /// admitted); everything after the scheme is kept verbatim. The last `/`
    /// in the authority splits origin from UUID so an origin with a path-free
    /// authority round-trips (Chrome serializes a blob URL's origin without
    /// any trailing slash).
    #[must_use]
    pub fn parse(url: &'a str) -> Option<BlobUrl<'a>> {
        let rest = strip_scheme(url, "blob:")?;
        let slash = rest.rfind('/')?;
        let origin = &rest[..slash];
        let uuid = &rest[slash + 1..];
        (!origin.is_empty() && !uuid.is_empty()).then_some(BlobUrl { origin, uuid })
    }
}

/// A `blob:` URL registry keyed on UUID.
#[derive(Debug, Default)]
pub struct BlobRegistry {
    by_id: FxHashMap<String, BlobEntry>,
    total_bytes: usize,
}

impl BlobRegistry {
    /// 32 MiB per blob — the turbo-surf cap on one `createObjectURL` payload.
    pub const MAX_PER_BLOB: usize = 32 * 1024 * 1024;
    /// 128 MiB total — the turbo-surf cap on the in-flight blob table.
    pub const MAX_TOTAL: usize = 128 * 1024 * 1024;

    /// A fresh, empty registry.
    #[must_use]
    pub fn new() -> BlobRegistry {
        BlobRegistry::default()
    }

    /// Register a blob for `uuid` in `origin` with `mime` and `bytes`.
    /// Returns `Err(BlobError)` when any argument is empty / contains
    /// control characters, when the UUID is already registered, or when a
    /// budget is exceeded.
    pub fn register(
        &mut self,
        uuid: &str,
        origin: &str,
        mime: &str,
        bytes: Arc<[u8]>,
    ) -> Result<(), BlobError> {
        if !is_well_formed_identifier(uuid) || !is_well_formed_identifier(origin) {
            return Err(BlobError::InvalidArgument);
        }
        if contains_ascii_control(mime) {
            return Err(BlobError::InvalidArgument);
        }
        if bytes.len() > Self::MAX_PER_BLOB {
            return Err(BlobError::OverSizeLimit);
        }
        if self.by_id.contains_key(uuid) {
            return Err(BlobError::Duplicate);
        }
        let new_total = self.total_bytes.saturating_add(bytes.len());
        if new_total > Self::MAX_TOTAL {
            return Err(BlobError::OverTotalLimit);
        }
        self.total_bytes = new_total;
        self.by_id.insert(
            uuid.to_owned(),
            BlobEntry {
                mime: mime.to_ascii_lowercase(),
                bytes,
                origin: origin.to_owned(),
            },
        );
        Ok(())
    }

    /// Drop the entry for `uuid`; returns whether one was present.
    pub fn revoke(&mut self, uuid: &str) -> bool {
        let Some(entry) = self.by_id.remove(uuid) else {
            return false;
        };
        self.total_bytes = self.total_bytes.saturating_sub(entry.bytes.len());
        true
    }

    /// Look up a `blob:ORIGIN/UUID` URL. Returns the entry only when the UUID
    /// is registered and the URL's origin matches the entry's origin; every
    /// other case is `None` (unregistered, revoked, cross-origin, parse
    /// failure). The entry is returned by reference so the caller can share
    /// its `Arc<[u8]>` without another allocation.
    #[must_use]
    pub fn lookup(&self, url: &str) -> Option<&BlobEntry> {
        let BlobUrl { origin, uuid } = BlobUrl::parse(url)?;
        let entry = self.by_id.get(uuid)?;
        (entry.origin == origin).then_some(entry)
    }

    /// How many entries are currently registered.
    #[must_use]
    pub fn len(&self) -> usize {
        self.by_id.len()
    }

    /// Whether there are no entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty()
    }

    /// The sum of registered blobs' sizes, in bytes.
    #[must_use]
    pub fn total_bytes(&self) -> usize {
        self.total_bytes
    }

    /// Drop every entry. Used by the host on document teardown.
    pub fn clear(&mut self) {
        self.by_id.clear();
        self.total_bytes = 0;
    }
}

/// Case-insensitive scheme strip: `strip_scheme("Blob:foo", "blob:")` is
/// `Some("foo")`. The stripped text keeps its original case.
fn strip_scheme<'a>(url: &'a str, scheme: &str) -> Option<&'a str> {
    if url.len() < scheme.len() {
        return None;
    }
    let (head, rest) = url.split_at(scheme.len());
    head.eq_ignore_ascii_case(scheme).then_some(rest)
}

/// A UUID / origin string is well formed when it is non-empty, has no ASCII
/// control characters, and holds no whitespace. The registry does not parse
/// the UUID as a 36-char dashed literal (turbo-surf's host-minted identifiers
/// may be shorter) — the host picks the shape and the registry only enforces
/// that the identifier is a usable, printable token.
fn is_well_formed_identifier(value: &str) -> bool {
    !value.is_empty() && !value.bytes().any(|b| b.is_ascii_control() || b == b' ')
}

/// Any ASCII control byte disqualifies a string (MIME types come straight
/// from the host, which has already lowered them, but we guard against a
/// stray `\r\n` smuggling attempt from an unsanitized caller).
fn contains_ascii_control(value: &str) -> bool {
    value.bytes().any(|b| b.is_ascii_control())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(payload: &[u8]) -> Arc<[u8]> {
        Arc::from(payload)
    }

    #[test]
    fn parse_blob_url_splits_origin_and_uuid() {
        let url = "blob:https://example.com/abc-123";
        let parsed = BlobUrl::parse(url).expect("parse");
        assert_eq!(parsed.origin, "https://example.com");
        assert_eq!(parsed.uuid, "abc-123");
    }

    #[test]
    fn parse_blob_url_is_scheme_case_insensitive() {
        let parsed = BlobUrl::parse("BLOB:https://a.test/u").expect("parse");
        assert_eq!(parsed.origin, "https://a.test");
        assert_eq!(parsed.uuid, "u");
    }

    #[test]
    fn parse_blob_url_requires_both_parts() {
        assert!(BlobUrl::parse("blob:").is_none(), "no body");
        assert!(BlobUrl::parse("blob:nothing").is_none(), "no slash");
        assert!(BlobUrl::parse("blob:/uuid-only").is_none(), "empty origin");
        assert!(BlobUrl::parse("blob:origin/").is_none(), "empty uuid");
        assert!(
            BlobUrl::parse("http://example.com/x").is_none(),
            "wrong scheme"
        );
    }

    #[test]
    fn register_and_lookup_roundtrip() {
        let mut reg = BlobRegistry::new();
        reg.register("u1", "https://origin.test", "image/png", bytes(b"PNG\0"))
            .expect("register");
        let entry = reg
            .lookup("blob:https://origin.test/u1")
            .expect("same-origin match");
        assert_eq!(entry.mime, "image/png");
        assert_eq!(entry.origin, "https://origin.test");
        assert_eq!(&entry.bytes[..], b"PNG\0");
        assert_eq!(reg.len(), 1);
        assert_eq!(reg.total_bytes(), 4);
        assert!(!reg.is_empty());
    }

    #[test]
    fn lookup_rejects_cross_origin_url() {
        let mut reg = BlobRegistry::new();
        reg.register("u1", "https://a.test", "image/png", bytes(b"\0"))
            .expect("register");
        assert!(reg.lookup("blob:https://b.test/u1").is_none());
        assert!(reg.lookup("blob:https://a.test:8443/u1").is_none());
    }

    #[test]
    fn lookup_rejects_unregistered_or_malformed() {
        let mut reg = BlobRegistry::new();
        reg.register("u1", "https://a.test", "image/png", bytes(b"\0"))
            .expect("register");
        assert!(
            reg.lookup("blob:https://a.test/u2").is_none(),
            "unknown uuid"
        );
        assert!(reg.lookup("not a blob url").is_none());
    }

    #[test]
    fn revoke_removes_entry_and_frees_bytes() {
        let mut reg = BlobRegistry::new();
        reg.register("u1", "https://a.test", "image/png", bytes(&[0u8; 32]))
            .expect("register");
        assert_eq!(reg.total_bytes(), 32);
        assert!(reg.revoke("u1"));
        assert_eq!(reg.len(), 0);
        assert_eq!(reg.total_bytes(), 0);
        assert!(reg.lookup("blob:https://a.test/u1").is_none());
        // Second revoke: no entry, returns false.
        assert!(!reg.revoke("u1"));
    }

    #[test]
    fn register_rejects_empty_uuid_or_origin() {
        let mut reg = BlobRegistry::new();
        assert_eq!(
            reg.register("", "https://a.test", "image/png", bytes(b"\0")),
            Err(BlobError::InvalidArgument)
        );
        assert_eq!(
            reg.register("u", "", "image/png", bytes(b"\0")),
            Err(BlobError::InvalidArgument)
        );
    }

    #[test]
    fn register_rejects_control_chars_and_whitespace() {
        let mut reg = BlobRegistry::new();
        assert_eq!(
            reg.register("u 1", "https://a.test", "image/png", bytes(b"\0")),
            Err(BlobError::InvalidArgument)
        );
        assert_eq!(
            reg.register("u1", "https://a.test", "image/png\r\n", bytes(b"\0")),
            Err(BlobError::InvalidArgument)
        );
    }

    #[test]
    fn register_normalises_mime_to_lowercase() {
        let mut reg = BlobRegistry::new();
        reg.register("u1", "https://a.test", "Image/PNG", bytes(b"\0"))
            .expect("register");
        assert_eq!(
            reg.lookup("blob:https://a.test/u1").unwrap().mime,
            "image/png"
        );
    }

    #[test]
    fn register_rejects_duplicate_uuid() {
        let mut reg = BlobRegistry::new();
        reg.register("u1", "https://a.test", "image/png", bytes(b"\0"))
            .expect("register");
        assert_eq!(
            reg.register("u1", "https://a.test", "image/png", bytes(b"\0")),
            Err(BlobError::Duplicate)
        );
    }

    #[test]
    fn register_rejects_per_blob_over_limit() {
        let mut reg = BlobRegistry::new();
        let huge: Arc<[u8]> = Arc::from(vec![0u8; BlobRegistry::MAX_PER_BLOB + 1]);
        assert_eq!(
            reg.register("u1", "https://a.test", "image/png", huge),
            Err(BlobError::OverSizeLimit)
        );
    }

    #[test]
    fn register_rejects_total_over_limit() {
        // Simulate a registry nearly at its total cap, then try to add one
        // more that would push it past. `total_bytes` is wound up by one
        // tiny registration + direct field write — a 128 MiB test allocation
        // would run minutes on CI tier 1, and the budget math has no hidden
        // state (one checked addition in `register`).
        let mut reg = BlobRegistry::new();
        reg.register("seed", "https://a.test", "image/png", bytes(b"\0"))
            .expect("seed");
        reg.total_bytes = BlobRegistry::MAX_TOTAL;
        let overflow: Arc<[u8]> = Arc::from(vec![0u8; 1]);
        assert_eq!(
            reg.register("tip-over", "https://a.test", "image/png", overflow),
            Err(BlobError::OverTotalLimit)
        );
    }

    #[test]
    fn clear_drops_every_entry() {
        let mut reg = BlobRegistry::new();
        reg.register("u1", "https://a.test", "image/png", bytes(b"\0"))
            .expect("one");
        reg.register("u2", "https://a.test", "image/png", bytes(b"\0"))
            .expect("two");
        reg.clear();
        assert!(reg.is_empty());
        assert_eq!(reg.total_bytes(), 0);
    }
}
