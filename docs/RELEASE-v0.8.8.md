# v0.8.8 release notes

This summary describes integrated changes on `release/0.8.8`. Linked measurement
receipts identify their exact source and acceptance scope. This is not a
publication or full-matrix acceptance receipt. Candidate manifests are now prepared at 0.8.8 on the separate preparation branch; this does not change registry availability.
The [changelog](../CHANGELOG.md#unreleased--v088) contains the detailed changes;
[PUBLISHING.md](../PUBLISHING.md) governs the remaining release procedure.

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

- Generated Chrome 158 / V8 15.8.62.31 development graph, task-boundary callbacks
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

## Remaining release work

The V8 158 implementation and scoped platform/package validation under #480 are
complete: all 27 jobs passed on native graph `5444d3eb` in
[CI run 46648251213](https://github.com/miaskiewicz/turbo-dom/actions/runs/46648251213).
All six Windows/Linux x64/ARM64 default/simdutf lanes executed native and extracted
package contracts. Existing macOS evidence retains its recorded scope. Later frozen-base and review fixes change native browser-environment/core sources
as well as npm; their validation is separate from that earlier platform receipt.
See the [final native receipt](../tools/parity/evidence/v8-158-final-native-package-ci.md).

The eight matching SDK bundles now have permanent checksum-pinned release assets.
The active publisher requires eight native packaged/extracted contract jobs, matching
distributions and post-upload registry verification before dependent publication.
Product release CI and registry checks remain gates; source validation alone does
not establish publication. Follow
[PACKAGING-158.md](../crates/turbo-dom-v8/PACKAGING-158.md) and
[RELEASE-AUDIT-158.md](../crates/turbo-dom-v8/RELEASE-AUDIT-158.md).

Retained-page repaint (#585) is included in v0.8.8 with conservative full fallbacks;
incremental style/layout and wider incremental effect groups are not implemented.
The APIs above do not establish independent component layout or universal browser
pixels. Scoped native and codec receipts are recorded, including all three unchanged
100% raster floors. Full release/platform CI and publication gates still apply.

The [affected-line mutation evidence](../tools/parity/evidence/affected-mutations-daa4.md)
accounts for 140 selected mutations across recorded source/feature graphs:
108 caught, 31 compiler-unviable and one conditionally equivalent survivor.
It is not the full 25-shard mutation sweep, which remains a prerelease check.
Private preparation has aligned versions and recorded the
[public Rust API audit](../tools/release/public-api-0.8.8.txt). Required coverage/CI
on the final graph, portable SDK distribution and publication gates remain
necessary.
No PR, tag or publication is created by these notes.

## Required before release

Both pending native core experiments must receive valid full-workload benchmarks
before release: omitting the unused generic named-property interceptor and
skipping ownership reconciliation only when there is no pending work. Both are
built and correctness-tested, but neither has an accepted speed result or is
merged. Benchmark only after coordinating a low-load window. Keep or discard each
from measured wall/CPU results and downstream validation, then freeze the final
source before the complete release CI/mutation sweep.

The preparation branch does not authorize a merge, PR, tag or publication. The
accepted consumer pin remains `6d575412dc7f2789aa6d12b3d57a8617fb7630fb` until a
separate reviewed integration. Turbo-html2pdf is validating that exact graph in a
fresh chat; turbo-test owns its five-consumer acceptance.
