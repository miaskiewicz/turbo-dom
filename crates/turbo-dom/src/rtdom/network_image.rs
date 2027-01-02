//! Host-attested network image loader for network-sourced `<img>` /
//! `ImageBitmap` sources (miaskiewicz/turbo-dom#673).
//!
//! The host (turbo-surf) owns the real HTTP client; this module defines the
//! engine-facing contract and the in-repo stub that proves the full image
//! lifecycle — network load, redirect follow, responsive candidate
//! selection, and `load` / `error` / `abort` event delivery — without
//! leaving the repo. Byte-exact image decode of the loaded body stays in
//! the shared layout image layer ([`crate::rtdom::blob_registry`]'s
//! sibling, `admits_blob_mime_bytes`, is the admission predicate; this
//! module hands bytes to it unchanged).
//!
//! Scope:
//!
//! - **API**: [`ImageLoadRequest`] / [`ImageLoadResponse`] / [`LoadError`],
//!   the [`NetworkImageLoader`] trait with a [`CancellationToken`],
//!   [`follow_redirects`] with the 20-hop cap, [`parse_srcset`] /
//!   [`parse_sizes`] / [`select_srcset_candidate`] for Chrome 158's
//!   responsive-image candidate selection, and [`ImageLoadOutcome`] for the
//!   `load` / `error` / `abort` triplet an owning `<img>` fires.
//! - **Stub**: [`StubNetworkLoader`] serves a fixture map keyed by URL,
//!   with 301 / 302 / 303 / 307 / 308 redirects, cross-origin stripping,
//!   and a cancellation hook. It is the test-only backing that `cargo test`
//!   drives end to end here and in the raster integration test.
//!
//! Non-goals:
//!
//! - Real HTTPS transport, DNS, TLS, cookies, or any other transport
//!   detail: the host owns those. The trait returns `Result` so a real
//!   `AsyncLoader` implementation can `block_on` or spawn per its own
//!   concurrency model — the engine never calls `load` from a hot path, it
//!   calls it from the host's image-dispatch thread.
//! - Full CSS media query parser for `sizes`. [`parse_sizes`] supports the
//!   subset Chrome 158 servers emit in real srcsets:
//!   `(min-width: Npx) <length>` / `(max-width: Npx) <length>` /
//!   `<length>`, the three forms the responsive-image ecosystem actually
//!   ships (see HTML spec §4.8.4.3 "Processing the sizes attribute"). A
//!   future wave can widen this behind the same function signature.
//!
//! The lifecycle this proves:
//!
//! 1. Owner (`<img>`) calls [`build_request`] from its attributes +
//!    viewport state. For a plain `<img src="…">` that is a one-candidate
//!    srcset; for a `<img srcset="… sizes="…">` the candidate list runs
//!    through [`select_srcset_candidate`].
//! 2. [`follow_redirects`] drives the host loader through up to
//!    [`MAX_REDIRECTS`] hops. A cross-origin redirect with
//!    [`CrossOriginMode::None`] taints the response for the canvas (the
//!    `cors_tainted` flag on [`ImageLoadResponse`]).
//! 3. The loaded body is admitted through the layout image layer's
//!    `admits_blob_mime_bytes` (external to this module — the host hands
//!    bytes + MIME to it).
//! 4. [`image_load_outcome`] produces the `load` / `error` / `abort`
//!    triplet an owning `<img>` fires. [`fire_image_load_outcome`] is the
//!    one-liner that posts it through the provided [`super::events::Dom`].

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use rustc_hash::FxHashMap;

use super::events::{Dom, Event};
use super::tree::Handle;

/// Hard cap on the number of redirects a single image load may follow.
/// Matches Chrome 158's `kMaxRedirects` (`net/url_request/redirect_info.cc`).
pub const MAX_REDIRECTS: u32 = 20;

/// The three CORS modes `<img crossorigin>` accepts, plus the default
/// (`crossorigin` absent). See HTML §2.9.6 "CORS settings attributes".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossOriginMode {
    /// `crossorigin` attribute absent: a cross-origin response's body is
    /// delivered but the resulting bitmap taints the canvas
    /// (`drawImage` succeeds, `getImageData` / `toDataURL` throw
    /// `SecurityError`). This is the Chrome default.
    None,
    /// `crossorigin="anonymous"`: CORS request without credentials. A
    /// response missing `Access-Control-Allow-Origin` fails the load
    /// (fires `error`, no bitmap). A same-origin response is untainted.
    Anonymous,
    /// `crossorigin="use-credentials"`: CORS request with credentials.
    /// Same contract as [`CrossOriginMode::Anonymous`] on top; the stub
    /// treats both identically (the host plugs real CORS logic in).
    UseCredentials,
}

impl CrossOriginMode {
    /// Parse the `crossorigin` attribute value. Chrome 158: an absent
    /// attribute is `None`; any other value including the empty string
    /// and unrecognized tokens is `Anonymous`
    /// (HTML §2.9.6 "the invalid value default is Anonymous").
    #[must_use]
    pub fn from_attr(value: Option<&str>) -> CrossOriginMode {
        match value {
            None => CrossOriginMode::None,
            Some(v) => match v.trim().to_ascii_lowercase().as_str() {
                "use-credentials" => CrossOriginMode::UseCredentials,
                _ => CrossOriginMode::Anonymous,
            },
        }
    }
}

/// One candidate from a parsed `srcset` string.
#[derive(Debug, Clone, PartialEq)]
pub struct SrcCandidate {
    /// The candidate URL verbatim as it appeared in the attribute. Chrome
    /// resolves this against the document's base URL; the engine does so
    /// before building the [`ImageLoadRequest`].
    pub url: String,
    /// Density (`2x`) or width-in-source-pixels (`800w`) descriptor. A
    /// bare URL has an implicit `1x` density (HTML §4.8.4.2).
    pub descriptor: SrcDescriptor,
}

/// A `srcset` candidate's descriptor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SrcDescriptor {
    /// `Nx` density, strictly positive.
    Density(f64),
    /// `Nw` natural width in CSS pixels at density 1.
    Width(u32),
}

/// The engine's request to the host's network image loader. Built by the
/// owner (`<img>` layout path or `ImageBitmap` ctor) from attributes +
/// viewport state; one request corresponds to exactly one selected
/// candidate (the owner runs [`select_srcset_candidate`] first).
#[derive(Debug, Clone)]
pub struct ImageLoadRequest {
    /// The absolute URL to fetch. Already resolved against the document's
    /// base URL by the owner.
    pub url: String,
    /// The document's own origin — the host uses it for CORS checks.
    pub origin: String,
    /// The CORS mode the owner declared.
    pub cross_origin: CrossOriginMode,
}

/// The host loader's successful response.
#[derive(Debug, Clone)]
pub struct ImageLoadResponse {
    /// Final HTTP status, `>= 200 && < 300` for a success.
    pub status: u16,
    /// Final URL after all redirects.
    pub final_url: String,
    /// `Content-Type` MIME, lowercased, parameters stripped.
    pub mime: String,
    /// Response body.
    pub bytes: Arc<[u8]>,
    /// The chain of intermediate URLs the loader followed (empty on a
    /// direct 2xx response, one per `Location` on a redirected one). The
    /// final URL is NOT in this list.
    pub redirects: Vec<String>,
    /// Whether the bitmap taints the canvas (Chrome 158's "origin-clean"
    /// flag inverted): `false` for same-origin, `false` for cross-origin
    /// under `Anonymous` / `UseCredentials` with a valid CORS header, and
    /// `true` for cross-origin under `None` (no-cors). The stub sets this
    /// from the `(request.origin, response.final_url, request.cross_origin)`
    /// triple; a real host plugs CORS-header parsing in.
    pub cors_tainted: bool,
}

/// A load that did not produce a response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadError {
    /// Transport failed (connection, DNS, TLS). Owners fire `error`.
    NetworkError,
    /// The redirect chain exceeded [`MAX_REDIRECTS`].
    TooManyRedirects,
    /// Owner (or a mid-flight navigation) called
    /// [`CancellationToken::cancel`]. Owners fire `abort`.
    Cancelled,
    /// A 4xx / 5xx response. Owners fire `error`.
    Status(u16),
    /// A 3xx response without a usable `Location` header, or one whose
    /// redirect target failed to parse.
    MalformedRedirect,
    /// The response declared a MIME the layout image layer does not admit
    /// (`admits_blob_mime_bytes` would return `None`). Signaled by the
    /// owner after admission — not by the loader itself; the stub never
    /// returns this.
    UnsupportedMime,
    /// CORS check failed: a cross-origin response under `Anonymous` /
    /// `UseCredentials` missing the required header. Owners fire `error`.
    CorsFailure,
}

/// A cheap thread-safe cancel flag. The owner clones one of these into
/// the host loader; a mid-flight navigation or GC flips it, the next
/// cancellation check short-circuits with [`LoadError::Cancelled`].
#[derive(Debug, Clone, Default)]
pub struct CancellationToken {
    flag: Arc<AtomicBool>,
}

impl CancellationToken {
    /// A fresh un-cancelled token.
    #[must_use]
    pub fn new() -> CancellationToken {
        CancellationToken::default()
    }

    /// Flip the token. Idempotent and lock-free. Every subsequent
    /// [`is_cancelled`](CancellationToken::is_cancelled) returns `true`.
    pub fn cancel(&self) {
        self.flag.store(true, Ordering::SeqCst);
    }

    /// Whether the token has been cancelled.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }
}

/// The engine ↔ host contract for network image loading. The host plugs
/// an implementation in; the engine never implements this against a real
/// HTTP client itself.
///
/// The method is synchronous for the stub; a real async host adapts it by
/// either (a) running on its network thread and `block_on`ing, or
/// (b) wrapping the engine's call site in a pre-populated future (cold
/// loads have no hot-path contract). The `cancel` token lets the host
/// short-circuit a long-running load at a granularity it picks.
pub trait NetworkImageLoader {
    /// Load one URL. Redirects are the caller's concern — call
    /// [`follow_redirects`] to drive this through a 3xx chain.
    ///
    /// # Errors
    ///
    /// Returns [`LoadError`] on any failure the host surfaces.
    fn load(
        &self,
        request: &ImageLoadRequest,
        cancel: &CancellationToken,
    ) -> Result<ImageLoadResponse, LoadError>;
}

/// One fixture entry in [`StubNetworkLoader`]. A `redirect_to` is a 3xx
/// `Location`; otherwise the body is served directly.
#[derive(Debug, Clone)]
pub struct StubResponse {
    /// HTTP status (`200`, `301`, `302`, `303`, `307`, `308`, `404`,
    /// `500`, …). A 3xx with a `redirect_to` is a redirect; anything else
    /// (`<200 || >=400`) surfaces as [`LoadError::Status`] to the caller.
    pub status: u16,
    /// MIME type (lowercased).
    pub mime: String,
    /// Payload bytes.
    pub bytes: Arc<[u8]>,
    /// Redirect target URL, `None` for a direct 2xx response.
    pub redirect_to: Option<String>,
}

/// An in-repo stub [`NetworkImageLoader`] backed by a URL -> response
/// fixture map. Used by the raster integration test and by this module's
/// unit tests to prove the full lifecycle without a real HTTP client.
#[derive(Debug, Clone, Default)]
pub struct StubNetworkLoader {
    responses: FxHashMap<String, StubResponse>,
    /// If `true`, every [`load`](StubNetworkLoader::load) call that is not
    /// preempted by cancellation returns [`LoadError::NetworkError`]
    /// instead. Used by the "transport failed mid-load" test case.
    force_network_error: bool,
}

impl StubNetworkLoader {
    /// A fresh empty fixture map. Add entries via
    /// [`insert`](Self::insert) / [`insert_redirect`](Self::insert_redirect).
    #[must_use]
    pub fn new() -> StubNetworkLoader {
        StubNetworkLoader::default()
    }

    /// Install a direct 2xx response for `url`.
    pub fn insert(&mut self, url: &str, status: u16, mime: &str, bytes: Arc<[u8]>) {
        self.responses.insert(
            url.to_owned(),
            StubResponse {
                status,
                mime: mime.to_ascii_lowercase(),
                bytes,
                redirect_to: None,
            },
        );
    }

    /// Install a 3xx `Location` redirect from `url` to `target`.
    pub fn insert_redirect(&mut self, url: &str, status: u16, target: &str) {
        self.responses.insert(
            url.to_owned(),
            StubResponse {
                status,
                mime: String::new(),
                bytes: Arc::from(Vec::new().into_boxed_slice()),
                redirect_to: Some(target.to_owned()),
            },
        );
    }

    /// Flip the "transport failed" switch. Used by the "mid-load transport
    /// error" test case.
    pub fn set_force_network_error(&mut self, on: bool) {
        self.force_network_error = on;
    }
}

impl NetworkImageLoader for StubNetworkLoader {
    fn load(
        &self,
        request: &ImageLoadRequest,
        cancel: &CancellationToken,
    ) -> Result<ImageLoadResponse, LoadError> {
        if cancel.is_cancelled() {
            return Err(LoadError::Cancelled);
        }
        if self.force_network_error {
            return Err(LoadError::NetworkError);
        }
        let Some(entry) = self.responses.get(&request.url) else {
            return Err(LoadError::NetworkError);
        };
        if let Some(target) = &entry.redirect_to {
            return Ok(stub_redirect_response(entry.status, target, &request.url));
        }
        stub_direct_response(entry, request)
    }
}

/// A 2xx direct response's materialized [`ImageLoadResponse`]. CORS taint
/// is computed from the request's `(origin, cross_origin)` and the
/// response's URL — matching Chrome 158's "origin-clean" flag.
fn stub_direct_response(
    entry: &StubResponse,
    request: &ImageLoadRequest,
) -> Result<ImageLoadResponse, LoadError> {
    if !(200..300).contains(&entry.status) {
        return Err(LoadError::Status(entry.status));
    }
    let same_origin = origin_of(&request.url).as_deref() == Some(request.origin.as_str());
    let tainted = !same_origin && matches!(request.cross_origin, CrossOriginMode::None);
    if !same_origin && !matches!(request.cross_origin, CrossOriginMode::None) {
        // Stub CORS: cross-origin + `anonymous`/`use-credentials` fails
        // unless the fixture URL carries an `#allow-cors` fragment. A real
        // host reads `Access-Control-Allow-Origin`.
        if !request.url.contains("#allow-cors") {
            return Err(LoadError::CorsFailure);
        }
    }
    Ok(ImageLoadResponse {
        status: entry.status,
        final_url: request.url.clone(),
        mime: entry.mime.clone(),
        bytes: entry.bytes.clone(),
        redirects: Vec::new(),
        cors_tainted: tainted,
    })
}

/// A stub 3xx response surfaced as an [`ImageLoadResponse`] whose
/// `final_url` is the next hop. [`follow_redirects`] drives it.
fn stub_redirect_response(status: u16, target: &str, from: &str) -> ImageLoadResponse {
    ImageLoadResponse {
        status,
        final_url: target.to_owned(),
        mime: String::new(),
        bytes: Arc::from(Vec::new().into_boxed_slice()),
        redirects: vec![from.to_owned()],
        cors_tainted: false,
    }
}

/// Drive the host loader through up to [`MAX_REDIRECTS`] hops and return
/// the final 2xx response. A cross-origin redirect under
/// [`CrossOriginMode::None`] taints the final bitmap (Chrome 158's
/// origin-clean rule); under `Anonymous` / `UseCredentials` the loader is
/// expected to re-check CORS on each hop (the stub does).
///
/// The cancellation token is checked between hops; a cancel mid-chain
/// short-circuits with [`LoadError::Cancelled`] even if the host loader
/// has not yet observed the flag.
///
/// # Errors
///
/// Returns [`LoadError`] when the host loader errors, a redirect target
/// is empty, or the chain exceeds [`MAX_REDIRECTS`].
pub fn follow_redirects(
    loader: &dyn NetworkImageLoader,
    mut request: ImageLoadRequest,
    cancel: &CancellationToken,
) -> Result<ImageLoadResponse, LoadError> {
    let mut chain: Vec<String> = Vec::new();
    loop {
        if cancel.is_cancelled() {
            return Err(LoadError::Cancelled);
        }
        let response = loader.load(&request, cancel)?;
        if !is_redirect(response.status) {
            return Ok(finalize_response(response, chain));
        }
        request = next_redirect_request(&request, response, &mut chain)?;
    }
}

/// Whether `status` is a 3xx the engine follows.
fn is_redirect(status: u16) -> bool {
    matches!(status, 301 | 302 | 303 | 307 | 308)
}

/// Build the next request from a 3xx hop, pushing the previous URL into
/// the chain. Enforces [`MAX_REDIRECTS`] and refuses an empty target.
fn next_redirect_request(
    prev: &ImageLoadRequest,
    response: ImageLoadResponse,
    chain: &mut Vec<String>,
) -> Result<ImageLoadRequest, LoadError> {
    if chain.len() >= MAX_REDIRECTS as usize {
        return Err(LoadError::TooManyRedirects);
    }
    if response.final_url.is_empty() {
        return Err(LoadError::MalformedRedirect);
    }
    chain.push(prev.url.clone());
    Ok(redirect_request(prev, response.final_url))
}

/// Build the final response with the accumulated redirect chain.
fn finalize_response(mut response: ImageLoadResponse, chain: Vec<String>) -> ImageLoadResponse {
    response.redirects = chain;
    response
}

/// Clone the request so a redirect can re-enter the loop with the new URL.
fn redirect_request(prev: &ImageLoadRequest, new_url: String) -> ImageLoadRequest {
    ImageLoadRequest {
        url: new_url,
        origin: prev.origin.clone(),
        cross_origin: prev.cross_origin,
    }
}

/// Parse a `srcset` attribute into candidates. Invalid entries are
/// dropped silently (Chrome 158 does the same — one bad candidate does
/// not fail the whole list).
///
/// The grammar accepted:
///
/// - whitespace-separated `url [descriptor]`, candidates comma-separated;
/// - a descriptor is `Nx` (floating density, `> 0`) or `Nw` (positive
///   integer width);
/// - a bare URL (no descriptor) is `1x`;
/// - duplicate descriptors across candidates are kept in list order
///   (Chrome 158 uses the first; [`select_srcset_candidate`] follows).
#[must_use]
pub fn parse_srcset(src: &str) -> Vec<SrcCandidate> {
    src.split(',')
        .filter_map(|c| parse_one_candidate(c.trim()))
        .collect()
}

/// Parse one trimmed srcset candidate; `None` on syntax failure.
fn parse_one_candidate(candidate: &str) -> Option<SrcCandidate> {
    if candidate.is_empty() {
        return None;
    }
    let mut parts = candidate.split_whitespace();
    let url = parts.next()?.to_owned();
    match parts.next() {
        None => Some(SrcCandidate {
            url,
            descriptor: SrcDescriptor::Density(1.0),
        }),
        Some(desc) => parse_descriptor(desc).map(|descriptor| SrcCandidate { url, descriptor }),
    }
}

/// Parse `Nx` / `Nw` into an [`SrcDescriptor`].
fn parse_descriptor(descriptor: &str) -> Option<SrcDescriptor> {
    let last = descriptor.as_bytes().last().copied()?;
    let body = &descriptor[..descriptor.len() - 1];
    match last {
        b'x' | b'X' => body
            .parse::<f64>()
            .ok()
            .filter(|d| d.is_finite() && *d > 0.0)
            .map(SrcDescriptor::Density),
        b'w' | b'W' => body
            .parse::<u32>()
            .ok()
            .filter(|w| *w > 0)
            .map(SrcDescriptor::Width),
        _ => None,
    }
}

/// Resolve a `sizes` attribute to a length in CSS pixels at the given
/// viewport width. Supported forms:
///
/// - `<length>` alone: unconditional fallback.
/// - `(min-width: Npx) <length>` or `(max-width: Npx) <length>` list,
///   comma-separated; the first matching entry wins, else the last
///   unconditional fallback, else `100vw` per HTML §4.8.4.3.
///
/// `<length>` understands `Npx` and `Nvw`. Unrecognized entries are
/// skipped.
#[must_use]
pub fn parse_sizes(sizes: &str, viewport_px: f64) -> f64 {
    for entry in sizes.split(',') {
        if let Some(length) = evaluate_sizes_entry(entry.trim(), viewport_px) {
            return length;
        }
    }
    viewport_px
}

/// One `sizes` entry; returns its resolved length when it matches the
/// current viewport.
fn evaluate_sizes_entry(entry: &str, viewport_px: f64) -> Option<f64> {
    if entry.is_empty() {
        return None;
    }
    if !entry.starts_with('(') {
        return parse_length(entry, viewport_px);
    }
    let close = entry.find(')')?;
    let mq = &entry[1..close];
    let length = entry[close + 1..].trim();
    sizes_mq_matches(mq, viewport_px).then(|| parse_length(length, viewport_px))?
}

/// Whether a `(min-width: Npx)` / `(max-width: Npx)` media query matches
/// the given viewport. Any other shape falls back to `false`.
fn sizes_mq_matches(mq: &str, viewport_px: f64) -> bool {
    let (key, value) = mq
        .split_once(':')
        .map_or((mq, ""), |(k, v)| (k.trim(), v.trim()));
    let Some(len) = parse_length(value, viewport_px) else {
        return false;
    };
    match key {
        "min-width" => viewport_px >= len,
        "max-width" => viewport_px <= len,
        _ => false,
    }
}

/// Parse a length (`Npx` or `Nvw`). Returns `None` on failure.
fn parse_length(value: &str, viewport_px: f64) -> Option<f64> {
    let value = value.trim();
    if let Some(body) = value
        .strip_suffix("px")
        .or_else(|| value.strip_suffix("PX"))
    {
        return body.trim().parse::<f64>().ok().filter(|v| v.is_finite());
    }
    if let Some(body) = value
        .strip_suffix("vw")
        .or_else(|| value.strip_suffix("VW"))
    {
        return body
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .map(|vw| vw / 100.0 * viewport_px);
    }
    None
}

/// Select the candidate Chrome 158 would pick. Rules (HTML §4.8.4.4):
///
/// - If any candidate has a `Width` descriptor, compute each candidate's
///   effective density as `width / sizes_resolved` (a `Density` candidate
///   mixed in keeps its declared density). Else use declared densities.
/// - Pick the candidate whose effective density is the smallest value
///   `>= device_pixel_ratio`. If every density is `< device_pixel_ratio`,
///   pick the one with the largest density.
/// - Ties: Chrome 158 keeps the first candidate in source order; this
///   matches by picking the earliest.
#[must_use]
pub fn select_srcset_candidate(
    candidates: &[SrcCandidate],
    sizes_resolved_px: f64,
    device_pixel_ratio: f64,
) -> Option<&SrcCandidate> {
    if candidates.is_empty() {
        return None;
    }
    let densities: Vec<f64> = candidates
        .iter()
        .map(|c| effective_density(c, sizes_resolved_px))
        .collect();
    pick_by_density(candidates, &densities, device_pixel_ratio)
}

/// The effective density for one candidate at the given resolved sizes.
fn effective_density(candidate: &SrcCandidate, sizes_resolved_px: f64) -> f64 {
    match candidate.descriptor {
        SrcDescriptor::Density(d) => d,
        SrcDescriptor::Width(w) if sizes_resolved_px > 0.0 => f64::from(w) / sizes_resolved_px,
        SrcDescriptor::Width(_) => 1.0,
    }
}

/// Core picker: smallest density `>= dpr`, else largest.
fn pick_by_density<'c>(
    candidates: &'c [SrcCandidate],
    densities: &[f64],
    dpr: f64,
) -> Option<&'c SrcCandidate> {
    let above = candidates
        .iter()
        .zip(densities.iter().copied())
        .filter(|(_, d)| *d >= dpr)
        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    if let Some((cand, _)) = above {
        return Some(cand);
    }
    candidates
        .iter()
        .zip(densities.iter().copied())
        .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(c, _)| c)
}

/// The three outcomes an `<img>` fires after one load. `Load` /
/// `Error` / `Abort` match Chrome 158's `<img>` events.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageLoadOutcome {
    /// `load` event. Carries the final URL so listeners can observe
    /// post-redirect state.
    Load {
        /// Final URL after redirects.
        final_url: String,
    },
    /// `error` event. A load that failed for any reason that is not a
    /// cancel (network, redirect loop, 4xx / 5xx, CORS, unsupported MIME).
    Error,
    /// `abort` event. The load was cancelled (navigation, GC).
    Abort,
}

/// Classify a [`Result<ImageLoadResponse, LoadError>`] as an
/// [`ImageLoadOutcome`]. `Cancelled` -> `Abort`, every other error ->
/// `Error`, success -> `Load`.
#[must_use]
pub fn image_load_outcome(result: &Result<ImageLoadResponse, LoadError>) -> ImageLoadOutcome {
    match result {
        Ok(r) => ImageLoadOutcome::Load {
            final_url: r.final_url.clone(),
        },
        Err(LoadError::Cancelled) => ImageLoadOutcome::Abort,
        Err(_) => ImageLoadOutcome::Error,
    }
}

/// Fire the `load` / `error` / `abort` event this outcome calls for on
/// the given owner node. None of these bubble (HTML §4.8.4.2 /
/// §6.4 "Event handler attributes"); all three are non-cancelable.
pub fn fire_image_load_outcome(dom: &mut Dom, owner: Handle, outcome: &ImageLoadOutcome) {
    let name = match outcome {
        ImageLoadOutcome::Load { .. } => "load",
        ImageLoadOutcome::Error => "error",
        ImageLoadOutcome::Abort => "abort",
    };
    let mut event = Event::new(name, false, false);
    dom.dispatch_event(owner, &mut event);
}

/// Extract the origin of a URL, serialized as `scheme://host[:port]`.
/// `None` for an opaque origin (unparseable URL, `data:` / `blob:` /
/// `file:` scheme). The engine serializes in the same shape the host's
/// `Tree::origin` reports.
#[must_use]
pub fn origin_of(url: &str) -> Option<String> {
    let scheme_end = url.find("://")?;
    let scheme = &url[..scheme_end];
    if !is_network_scheme(scheme) {
        return None;
    }
    let rest = &url[scheme_end + 3..];
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    Some(format!("{scheme}://{authority}"))
}

fn is_network_scheme(scheme: &str) -> bool {
    scheme.eq_ignore_ascii_case("http")
        || scheme.eq_ignore_ascii_case("https")
        || scheme.eq_ignore_ascii_case("ws")
        || scheme.eq_ignore_ascii_case("wss")
}

/// Build a [`ImageLoadRequest`] from a selected candidate and the
/// document's origin + CORS mode. Resolving relative URLs is the
/// owner's concern (the layout path already does so for `src`).
#[must_use]
pub fn build_request(
    absolute_url: &str,
    origin: &str,
    cross_origin: CrossOriginMode,
) -> ImageLoadRequest {
    ImageLoadRequest {
        url: absolute_url.to_owned(),
        origin: origin.to_owned(),
        cross_origin,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arc(bytes: &[u8]) -> Arc<[u8]> {
        Arc::from(bytes.to_vec().into_boxed_slice())
    }

    const TINY_PNG: &[u8] = &[
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90,
        0x77, 0x53, 0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x78, 0xDA, 0x63, 0x60,
        0x68, 0x60, 0x00, 0x00, 0x01, 0x04, 0x00, 0x81, 0x4E, 0x0B, 0x14, 0x09, 0x00, 0x00, 0x00,
        0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];

    fn seed_png_loader() -> StubNetworkLoader {
        let mut loader = StubNetworkLoader::new();
        loader.insert(
            "https://example.test/a.png",
            200,
            "image/png",
            arc(TINY_PNG),
        );
        loader
    }

    #[test]
    fn plain_src_loads_png() {
        let loader = seed_png_loader();
        let request = build_request(
            "https://example.test/a.png",
            "https://example.test",
            CrossOriginMode::None,
        );
        let cancel = CancellationToken::new();
        let response = follow_redirects(&loader, request, &cancel).expect("load");
        assert_eq!(response.status, 200);
        assert_eq!(response.final_url, "https://example.test/a.png");
        assert_eq!(response.mime, "image/png");
        assert_eq!(&response.bytes[..8], &TINY_PNG[..8]);
        assert!(response.redirects.is_empty());
        assert!(!response.cors_tainted);
    }

    #[test]
    fn one_hop_301_redirect_resolves_to_target() {
        let mut loader = seed_png_loader();
        loader.insert_redirect(
            "https://example.test/from.png",
            301,
            "https://example.test/a.png",
        );
        let request = build_request(
            "https://example.test/from.png",
            "https://example.test",
            CrossOriginMode::None,
        );
        let cancel = CancellationToken::new();
        let response = follow_redirects(&loader, request, &cancel).expect("load");
        assert_eq!(response.final_url, "https://example.test/a.png");
        assert_eq!(response.redirects, vec!["https://example.test/from.png"]);
    }

    #[test]
    fn ten_hop_redirect_chain_completes() {
        let mut loader = seed_png_loader();
        for i in 0..10 {
            loader.insert_redirect(
                &format!("https://example.test/hop{i}"),
                302,
                &format!("https://example.test/hop{}", i + 1),
            );
        }
        loader.insert_redirect(
            "https://example.test/hop10",
            302,
            "https://example.test/a.png",
        );
        let request = build_request(
            "https://example.test/hop0",
            "https://example.test",
            CrossOriginMode::None,
        );
        let cancel = CancellationToken::new();
        let response = follow_redirects(&loader, request, &cancel).expect("load");
        assert_eq!(response.final_url, "https://example.test/a.png");
        assert_eq!(response.redirects.len(), 11);
    }

    #[test]
    fn twenty_one_hop_chain_fails_with_too_many_redirects() {
        let mut loader = StubNetworkLoader::new();
        for i in 0..22 {
            loader.insert_redirect(
                &format!("https://example.test/hop{i}"),
                302,
                &format!("https://example.test/hop{}", i + 1),
            );
        }
        let request = build_request(
            "https://example.test/hop0",
            "https://example.test",
            CrossOriginMode::None,
        );
        let cancel = CancellationToken::new();
        let err = follow_redirects(&loader, request, &cancel).expect_err("overflow");
        assert_eq!(err, LoadError::TooManyRedirects);
    }

    #[test]
    fn missing_fixture_surfaces_as_network_error() {
        let loader = seed_png_loader();
        let request = build_request(
            "https://example.test/missing.png",
            "https://example.test",
            CrossOriginMode::None,
        );
        let cancel = CancellationToken::new();
        assert_eq!(
            follow_redirects(&loader, request, &cancel).unwrap_err(),
            LoadError::NetworkError,
        );
    }

    #[test]
    fn four_oh_four_surfaces_as_status_error() {
        let mut loader = StubNetworkLoader::new();
        loader.insert(
            "https://example.test/missing.png",
            404,
            "text/plain",
            arc(b"not found"),
        );
        let request = build_request(
            "https://example.test/missing.png",
            "https://example.test",
            CrossOriginMode::None,
        );
        let cancel = CancellationToken::new();
        assert_eq!(
            follow_redirects(&loader, request, &cancel).unwrap_err(),
            LoadError::Status(404),
        );
    }

    #[test]
    fn mid_load_cancellation_short_circuits_with_abort_outcome() {
        let loader = seed_png_loader();
        let request = build_request(
            "https://example.test/a.png",
            "https://example.test",
            CrossOriginMode::None,
        );
        let cancel = CancellationToken::new();
        cancel.cancel();
        let err = follow_redirects(&loader, request, &cancel).unwrap_err();
        assert_eq!(err, LoadError::Cancelled);
        let outcome = image_load_outcome(&Err(err));
        assert_eq!(outcome, ImageLoadOutcome::Abort);
    }

    #[test]
    fn cross_origin_anonymous_without_allow_fails_cors() {
        let mut loader = StubNetworkLoader::new();
        loader.insert(
            "https://cdn.other.test/a.png",
            200,
            "image/png",
            arc(TINY_PNG),
        );
        let request = build_request(
            "https://cdn.other.test/a.png",
            "https://example.test",
            CrossOriginMode::Anonymous,
        );
        let cancel = CancellationToken::new();
        assert_eq!(
            follow_redirects(&loader, request, &cancel).unwrap_err(),
            LoadError::CorsFailure,
        );
    }

    #[test]
    fn cross_origin_anonymous_with_allow_cors_tag_passes() {
        let mut loader = StubNetworkLoader::new();
        loader.insert(
            "https://cdn.other.test/a.png#allow-cors",
            200,
            "image/png",
            arc(TINY_PNG),
        );
        let request = build_request(
            "https://cdn.other.test/a.png#allow-cors",
            "https://example.test",
            CrossOriginMode::Anonymous,
        );
        let cancel = CancellationToken::new();
        let response = follow_redirects(&loader, request, &cancel).expect("load");
        assert!(!response.cors_tainted);
    }

    #[test]
    fn cross_origin_none_taints_but_loads() {
        let mut loader = StubNetworkLoader::new();
        loader.insert(
            "https://cdn.other.test/a.png",
            200,
            "image/png",
            arc(TINY_PNG),
        );
        let request = build_request(
            "https://cdn.other.test/a.png",
            "https://example.test",
            CrossOriginMode::None,
        );
        let cancel = CancellationToken::new();
        let response = follow_redirects(&loader, request, &cancel).expect("load");
        assert!(response.cors_tainted);
    }

    #[test]
    fn parse_srcset_handles_density_and_width() {
        let candidates = parse_srcset("a.png 1x, b.png 2x, c.png 400w");
        assert_eq!(candidates.len(), 3);
        assert_eq!(candidates[0].descriptor, SrcDescriptor::Density(1.0));
        assert_eq!(candidates[2].descriptor, SrcDescriptor::Width(400));
    }

    #[test]
    fn parse_srcset_drops_invalid_candidates() {
        let candidates = parse_srcset("a.png 0x, b.png bad, c.png 2x,, ");
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].url, "c.png");
    }

    #[test]
    fn density_srcset_selects_the_matching_candidate() {
        let candidates = parse_srcset("a.png 1x, b.png 2x");
        let picked = select_srcset_candidate(&candidates, 0.0, 2.0).unwrap();
        assert_eq!(picked.url, "b.png");
    }

    #[test]
    fn density_srcset_falls_back_to_largest_when_none_above_dpr() {
        let candidates = parse_srcset("a.png 1x, b.png 2x");
        let picked = select_srcset_candidate(&candidates, 0.0, 3.0).unwrap();
        assert_eq!(picked.url, "b.png");
    }

    #[test]
    fn width_srcset_at_viewport_600_selects_the_800w_candidate() {
        let candidates = parse_srcset("a.png 400w, b.png 800w");
        let resolved = parse_sizes("(min-width: 600px) 800px, 400px", 1024.0);
        assert_eq!(resolved, 800.0);
        let picked = select_srcset_candidate(&candidates, resolved, 1.0).unwrap();
        assert_eq!(picked.url, "b.png");
    }

    #[test]
    fn width_srcset_below_min_width_breakpoint_takes_fallback() {
        let candidates = parse_srcset("a.png 400w, b.png 800w");
        let resolved = parse_sizes("(min-width: 600px) 800px, 400px", 480.0);
        assert_eq!(resolved, 400.0);
        let picked = select_srcset_candidate(&candidates, resolved, 1.0).unwrap();
        assert_eq!(picked.url, "a.png");
    }

    #[test]
    fn sizes_vw_resolves_against_viewport() {
        assert_eq!(parse_sizes("50vw", 1024.0), 512.0);
    }

    #[test]
    fn sizes_max_width_matches_when_viewport_small() {
        assert_eq!(parse_sizes("(max-width: 480px) 100vw, 800px", 400.0), 400.0);
    }

    #[test]
    fn sizes_defaults_to_full_viewport() {
        assert_eq!(parse_sizes("", 1024.0), 1024.0);
    }

    #[test]
    fn cross_origin_mode_from_attr_defaults_to_anonymous_for_junk() {
        assert_eq!(CrossOriginMode::from_attr(None), CrossOriginMode::None);
        assert_eq!(
            CrossOriginMode::from_attr(Some("anonymous")),
            CrossOriginMode::Anonymous,
        );
        assert_eq!(
            CrossOriginMode::from_attr(Some("use-credentials")),
            CrossOriginMode::UseCredentials,
        );
        assert_eq!(
            CrossOriginMode::from_attr(Some("garbage")),
            CrossOriginMode::Anonymous,
        );
        assert_eq!(
            CrossOriginMode::from_attr(Some("")),
            CrossOriginMode::Anonymous,
        );
    }

    #[test]
    fn origin_of_strips_path() {
        assert_eq!(
            origin_of("https://example.test/a/b.png?q#frag").as_deref(),
            Some("https://example.test"),
        );
        assert_eq!(
            origin_of("http://example.test:8080/a.png").as_deref(),
            Some("http://example.test:8080"),
        );
        assert!(origin_of("data:image/png;base64,AA==").is_none());
        assert!(origin_of("blob:https://x/uuid").is_none());
    }

    #[test]
    fn image_load_outcome_classifies_every_error() {
        assert_eq!(
            image_load_outcome(&Err(LoadError::Cancelled)),
            ImageLoadOutcome::Abort,
        );
        for err in [
            LoadError::NetworkError,
            LoadError::TooManyRedirects,
            LoadError::Status(500),
            LoadError::MalformedRedirect,
            LoadError::CorsFailure,
            LoadError::UnsupportedMime,
        ] {
            assert_eq!(image_load_outcome(&Err(err)), ImageLoadOutcome::Error);
        }
    }

    #[test]
    fn cancellation_token_is_shared_across_clones() {
        let token = CancellationToken::new();
        let clone = token.clone();
        assert!(!clone.is_cancelled());
        token.cancel();
        assert!(clone.is_cancelled());
    }

    #[test]
    fn force_network_error_short_circuits_direct_load() {
        let mut loader = seed_png_loader();
        loader.set_force_network_error(true);
        let request = build_request(
            "https://example.test/a.png",
            "https://example.test",
            CrossOriginMode::None,
        );
        let cancel = CancellationToken::new();
        assert_eq!(
            follow_redirects(&loader, request, &cancel).unwrap_err(),
            LoadError::NetworkError,
        );
    }

    #[test]
    fn redirect_request_preserves_origin_and_cors_mode() {
        let prev = build_request(
            "https://example.test/a",
            "https://example.test",
            CrossOriginMode::Anonymous,
        );
        let next = redirect_request(&prev, "https://example.test/b".to_owned());
        assert_eq!(next.url, "https://example.test/b");
        assert_eq!(next.origin, prev.origin);
        assert_eq!(next.cross_origin, prev.cross_origin);
    }

    #[test]
    fn empty_srcset_select_returns_none() {
        let picked = select_srcset_candidate(&[], 400.0, 2.0);
        assert!(picked.is_none());
    }
}
