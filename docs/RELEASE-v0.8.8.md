# v0.8.8 release notes

Published on 2026-12-02 from the immutable `v0.8.8` tag at
`82d00da4e3a320aa9a18325f610c13a4fc233db2`. The npm package and all Rust
crates are live. [Publication hashes and final CI proof](../tools/release/publication-0.8.8.json)
record the actual downloads and tagged source. Historical measurement receipts
below keep their original source identities and scope.
The [changelog](../CHANGELOG.md#v088) contains the detailed changes;
[PUBLISHING.md](../PUBLISHING.md) documents normal and recovery publication.

The [feature guide](FEATURES-v0.8.8.md) maps all 19 completed milestone issues to
their APIs and limits. [npm usage](NPM-USAGE.md) and [building](BUILDING.md) hold
advanced options moved out of the shorter README.

## npm, Jest and Vitest

JavaScript remains the default DOM and CSS backend. `cssBackend: 'rust'` is an
explicit CSS opt-in; it does not select the standalone Rust browser environment.
The Node port of the full Rust environment remains unavailable via `domBackend`.

The npm runtime resolves anchor/area URL properties, image `src` and form
`action` using the document/base URL (#590), exposes the standard `NodeFilter`
constants through runtime/window and shared Jest/Vitest installation (#591), and
activates label controls for clicks on noninteractive descendants (#592). Fresh
Chrome 158 controls cover URL conversion ordering, interface descriptors and label
activation boundaries. Frozen relative document bases now retain their original
resolution across history updates in npm and the native environment (#593).
Connected base mutations, shadow structural changes, adoption and resets refresh
the appropriate frozen state; empty base URLs retain their dynamic fallback.
Authored URL attributes remain unchanged. Base and label classification use privately registered identities, with
explicit controls for overridden public methods and prototypes.

The final integrated review graph passed 1,365 npm tests, 32 Vitest tests and
3 Jest tests, with 100% line/function and 97.41% branch coverage. Both adversarial
review rounds, causal regressions and source-scoped validation are recorded in the
[review receipt](../tools/parity/evidence/adversarial-review-088.md).

Accepted work reduces selector preparation, encoding, native parsing, projection
and request assembly costs while retaining fresh validation and bounded caches.
Optional request/result protocols and their supported combinations are documented
in the [request](native-css-request-protocol.md) and
[result](native-css-result-protocol.md) contracts. Native assembly with complete
prefix reuse reduced native replay CPU by 10.38% and packed Vitest wall time by
0.99% against its matched preceding implementation. These are incremental results,
not JavaScript parity. See the [receipt](benchmarks/css-style-prefix-reuse-2026-11-29.json).
A later independent field-name encoding change measured 0.37% lower packed wall
time across seven ABBA blocks (six wins), with whole-suite CPU effectively flat.
All fresh validation remains; unknown names use the generic path. This is not a
new JavaScript-parity result. See its [receipt](benchmarks/css-key-encoding-2026-11-30.json).

A later cross-release comparison against published v0.8.6 JS CSS measured the
frozen Rust candidate 13.38% slower with 17.51% more child CPU (median of seven
ABBA blocks, identical 29-test inventories in all 28 runs). Runtime, parser and
artifact provenance also differ; this does not isolate CSS or establish parity.
The embedded candidate manifest was still 0.8.7, with v0.8.8 the development target.
[Complete cross-release receipt](benchmarks/css-v086-js-v088-rust-2026-11-30.json).

The [performance guide](PERFORMANCE.md) records the latest published **v0.8.7 JS**
versus private versioned **v0.8.8 Rust** comparison: 12.09% more wall time and
15.97% more child CPU across three ABBABAAB blocks (24 runs, all 29 tests pass).
The later bulk-descriptor and native-owned-result screens were effectively flat,
with mixed directions. No Rust CSS default switch follows from these results.
Historical same-package measurements remain [archived](benchmarks/README-HISTORY.md).

## Native DOM and V8

- Native element lookup skips the diagnostic named interceptor when logging is
  off, retaining logging mode and select's indexed handler. Three matched native
  UI ABBABAAB blocks averaged 4.26% less wall time and 3.50% less child CPU on the
  recorded frozen turbo-test/V8 graph, with all 7,526 tests passing per run.
  This is not an npm CSS or latest combined release benchmark; see the
  [full scope and checks](../tools/parity/evidence/core-interceptor-2026-12-02.md).

- Published Chrome 158 / V8 15.8.62.31 graph, task-boundary callbacks
  (#383), isolate-local timezone overrides (#501), and primitive DOM Fast API calls
  (#300). Downstream V8 consumers must use one coherent fork/SDK/bindings graph.
- Incremental UTF-16 `document.open`/`write`/`close` streams (#586), with document
  ownership, parser insertion, listener cleanup and readiness controls. Unsupported
  parser boundaries fail explicitly; see [DOCUMENT-STREAMS.md](DOCUMENT-STREAMS.md).
- Chrome-backed selector coercion/receiver and interest-lifecycle fixes, prototype
  safety controls, and bounded restart of invalidated stateful projections.
  The completed projection audit separates public Chrome evidence from injected
  stress controls; see the [audit](../tools/parity/evidence/pseudo-projection-588-closeout.md).
- Document stream cleanup clears private Document handler slots and preserves
  reassignment, using captured operations and own-slot descriptors to avoid
  inherited prototype getters.
- Focus-removal events before detachment (#587), including shadow paths, adoption,
  listener reentry and interrupted-removal guards.
- `Element.checkVisibility` in npm and the native environment (#589), with box
  existence, flat-tree and option controls. Skipped `content-visibility:auto` state
  without an authoritative provider fails explicitly; see the
  [contract](../tools/parity/evidence/check-visibility-589.md).
- Chrome 158 document/fragment parser controls and actual `compatMode` propagation
  through native/WASM npm parsing, cloning and reset (#553). The
  [receipt](../tools/parity/evidence/parser-matrix-553-result.json) records supported
  entry points and exclusions; it does not claim universal browser parity.
- Bounded empty deferred-pin storage reuse. Strong handles are still released at
  reconciliation, oversized buffers discarded, and teardown drops the buffer.
  Three confirmation ABBA blocks averaged 0.45% faster UI execution and 0.47% less
  child CPU; the larger initial gain did not repeat. Final normal and snapshot
  gates each passed 1,246 tests, with six existing ignores, plus strict Clippy,
  formatting and complexity checks. Coverage was not rerun for this change.
  [Measurements and qualifications](../tools/parity/evidence/deferred-pin-storage-088.json).

## Layout, capture and visual comparison

Retained incremental repaint (#585) now builds on frozen prepared scenes. The
renderer compares every old/new paint input, repaints dependency-safe local
regions, and returns bounded replacement tiles. Missing mutation hints cannot
suppress damage. Stale/foreign identities, cancellation, errors and fallback-only
refusals preserve the previous frame. Topology/resource changes and wider effects
conservatively use full native repaint. This is not incremental style/layout or a
new whole-consumer speed claim. See the [API contract](../crates/turbo-dom-raster/RETAINED-REPAINT.md).
The raster-only CI gate passed strict checks, complete native tests and 100% line
coverage in default (5,730/5,730), AVIF (5,870/5,870) and JXL (5,756/5,756).
[Acceptance receipt](../tools/parity/evidence/retained-repaint-585.json).

- Resolve inherited percentage font sizes consistently in raster metadata and
  shadow layers; move decoded image storage into owned scenes without an extra
  RGBA clone. Mechanism-level allocation/work controls are separate from
  end-to-end performance claims.
- Correct absolute descendant placement in static flex items while preserving
  positioned/transformed containing blocks.
- Rust page-region capture (#581), with explicit coordinates, rounding, clipping
  and allocation limits. The original operation paints the prepared page then crops.
- Direct `PreparedScreenshot::paint_region` (#582) paints a bounded canonical
  window with exact reference pixels and explicit allocation/work receipts.
  Full-context preparation and decoding remain; sparse sources avoid a hidden
  full-page painting fallback. See the
  [region contract](../crates/turbo-dom-raster/README.md#direct-prepared-page-region-painting).
- Exact decoded-RGBA and prepared snapshot comparison (#584), masks, explicit
  transparent-RGB policy and PNG/JSON examples. Unequal dimensions fail; no implicit
  alignment, scaling or perceptual tolerance is added.
- Owned component/composed-source paint scenes (#583), retaining layout context,
  resources and ancestor effects. These are native Rust APIs; they do not add an
  npm raster interface or independent component layout. Closed shadow content
  requires trusted capture. See the [scene contract](../crates/turbo-dom-raster/COMPONENT-SCENES.md)
  and [executed acceptance scope](../tools/parity/evidence/raster-capture-scenes-088.md).

The final region implementation passed strict/native CI and unchanged 100% floors:
default 5,199/5,199, AVIF 5,339/5,339 and JXL 5,225/5,225 lines. Extracted archive
consumers also ran with diagnostics disabled. Cold preparation and repeated paint
receipts retain their measured scope; no independent-layout or balanced throughput
claim is implied. [Final region evidence](../tools/parity/evidence/region-582-final-validation.json).

The final adversarial-review graph also passed raster default/AVIF/JXL strict
CI and unchanged 100% coverage floors (5204/5204, 5344/5344, 5230/5230).
The [two-round review receipt](../tools/parity/evidence/adversarial-review-088.md)
records its source identity and qualifications.

## Third focused review

The [third-round receipt](../tools/parity/evidence/adversarial-review3-088.md)
records a corrected legacy JS form-state cache and bounded rejected-request
native CSS expansion. No new label-association or native lifecycle defect was
reproduced. Integrated npm validation passed 1,373 tests at 100% line/function
and 97.41% branch coverage, plus the existing 32 Vitest and 3 Jest tests and
additional adapter controls. Native browser-environment/core/raster inputs are
byte-identical to their recorded accepted validation graph; this is not a new
full platform or mutation sweep.

## Final release validation and publication

All 33 tag CI jobs passed in [run 46889075533](https://github.com/miaskiewicz/turbo-dom/actions/runs/46889075533),
including native/platform, npm/native/WASM, complexity and unchanged coverage gates.
The full final mutation sweep in [run 46878532222](https://github.com/miaskiewicz/turbo-dom/actions/runs/46878532222)
accounted for all 1,653 configured mutations across 31 shards. The older
[affected-line receipt](../tools/parity/evidence/affected-mutations-daa4.md) remains
historical scoped evidence, not the final complete sweep.

The named-property-interceptor experiment above was accepted after three balanced
full-workload blocks. The additional empty-work reconciliation shortcut was
rejected and is not in shipping source. No required experiment is pending for
this release; further npm Rust CSS performance work belongs to v0.8.9.

`turbo-dom`, `turbo-dom-layout`, `turbo-dom-raster` and `turbo-dom-browser-env`
0.8.8 are published on crates.io. The independently versioned forks are
`turbo-dom-v8` 158.0.0 and `turbo-dom-tiny-skia` 0.11.4. Download checksums match
the registry; all four family archives identify the exact tagged commit.
The npm package `@miaskiewicz/turbo-dom` 0.8.8 is public, its downloaded tarball
matches registry SHA-512, and native/JS CSS, native/Rust CSS and WASM-parser smoke
checks passed from that tarball. Both downstream release chats were notified to
replace temporary Git pins with the published crates and run their final gates.

The eight matching V8 SDK bundles have permanent checksum-pinned release assets.
Their native packaged/extracted contracts and source-byte verification passed
before V8 publication. Follow
[PACKAGING-158.md](../crates/turbo-dom-v8/PACKAGING-158.md) and
[RELEASE-AUDIT-158.md](../crates/turbo-dom-v8/RELEASE-AUDIT-158.md).
Direct V8 consumers still require one coherent archive/bindings graph.

Publication initially stopped before the first DOM-family upload because Cargo
could not select a removed path-source V8 package. The main-only helper fix
resolves its registry replacement first and rejects unrelated lockfile changes.
[Publication-only recovery 46908854575](https://github.com/miaskiewicz/turbo-dom/actions/runs/46908854575)
passed without moving the tag, changing Rust/runtime source, disabling Cargo
package verification, or lowering any coverage floor. It reused the original
tested native binaries and ran the original npm WASM/payload/glibc checks.

Retained repaint remains conservative: it is not incremental style/layout or
universal browser pixel parity. npm JavaScript remains the default CSS backend;
Rust CSS is an explicit opt-in, with no speed-parity claim.

## Historical local package preparation

The retired private preparation note recorded local checks on `6d575412`, with
later accepted interceptor runtime `dfce660f`. Those results remain historical:
1,373 npm tests, runtime lines/functions 100%, branches 97.41%, Vitest 32,
Jest 3, conformance 1,782 passed and nine existing skips. Real macOS ARM64
parser/CSS native and four WASM builds used Rust 1.98.0, bindgen 0.2.122 and
wasm-opt 117. These are not 0.8.10 results or a full platform archive proof.

Actual core/layout/raster/derivative archives passed Cargo verification and a
version-only extracted consumer passed 16 tests. Recorded compressed sizes were
880,860 / 7,396,895 / 644,908 / 214,108 bytes respectively. Browser-env was only
file-list inspected. The local Mac/WASM npm subset had 136 files, 17,373,499
compressed bytes and 41,655,085 unpacked bytes; other platforms were absent.
The original local JSON receipt was not retained, and old temporary paths are
not durable evidence. These preserved summary figures do not substitute for
current package verification. The existing [public API report](../tools/release/public-api-0.8.8.txt)
retains its own source/features scope.

Current release instructions live in [PUBLISHING.md](../PUBLISHING.md). Private
branch handoffs and their old “still open” gates are not the current release
state. The separately published V8 fork is covered by its registry/SDK receipt.
