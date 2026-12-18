# turbo-dom-raster changelog

Selected crate changes backfilled from the repository release history. Omitted versions do not imply no changes. Dates and the complete cross-crate history remain in the [root changelog](../../CHANGELOG.md). Release entries describe source changes; registry availability is established by the publishing workflow.

## [0.8.11] - Unreleased

User-authorized coverage floors are 99.9% for default, AVIF and JXL. Closeout uses
retained full reports plus focused proof, as requested, without full reruns.
Conditional projections are not fresh CI passes; see the [raw counts and
denominator limits](../../docs/RELEASE-v0.8.11.md#coverage-closeout-status).

The final family scope and later canvas/touch/npm binding changes are summarized
in the [release notes](../../docs/RELEASE-v0.8.11.md). Their host integration and
validation claims do not extend this crate's documented rendering or DOM contract.


- Add separately labelled sampled overwrite receipts inside shared opacity buffers. Keep unattenuated diagnostic replay distinct from original page alpha; refuse different faded-subgroup witnesses and unsupported paint.

- Add selected native alpha coverage and sampled opaque-overwrite evidence with separate plain, affine/clip, vector-mask, translucent-solid and selected opacity-group admission. Receipts replay actual native paint and reject unsupported profiles; they do not prove general browser occlusion.

- Fix screenshot viewport-height and media preference handling; improve bounded CanvasPattern replay and raster evidence.
- Unsupported sampling and alpha cases remain explicit; see [#672](https://github.com/miaskiewicz/turbo-dom/issues/672). Host source pixels and lifecycle remain in [#673](https://github.com/miaskiewicz/turbo-dom/issues/673).

Local rendering controls and the retained `1b6451543` runtime DOM measurement do not establish raster parity or an all-platform 0.8.11 artifact/consumer pass. See the [release notes](../../docs/RELEASE-v0.8.11.md) for pending final validation and deferred work.

## 0.8.10 — 2026-12-09

- Align DOM/layout/raster dependencies at 0.8.10. This release's raster changes are dependency/metadata alignment, not a new painting algorithm.
- Keep the independently published `turbo-dom-tiny-skia` at 0.11.4 and optional `turbo-dom-rav1d` at 1.1.0.

## 0.8.8

- Add retained-page repaint with owner/revision tokens, immutable comparisons, bounded replacement tiles and atomic full fallbacks. Preparing a scene still performs full style/layout.
- Add prepared page-region painting, exact decoded-RGBA comparisons, masks and PNG/JSON examples. Sparse source plans avoid full-page allocations only within the documented supported contract.
- Move decoded resources into owned scenes without an extra RGBA copy and correct inherited percentage font-size metadata.

## 0.8.7

- Resolve SVG custom-property fills/fallbacks and bounded embedded raster images; share stacking-context order with hit testing.

## 0.8.5

- Decode AVIF through `turbo-dom-rav1d` 1.1.0 on the calling thread. Its unwind-capable ABI lets decoder panics become broken images instead of process aborts; `panic = "unwind"` remains required.

## 0.8.3

- Add immutable `PreparedScreenshot` scenes, resource metadata capture, transparent backgrounds, independent device scale, colored masks and overflow-aware full-page bounds.

## Earlier releases and consolidation

The 0.6.0 consolidation established this crate's place in the shared family.
Older API, CSS, layout and host integration work is retained in the root release
history; this backfill does not infer a feature's first release from its current
presence. Existing source examples below the README's upgrade notes describe
the current API, while Chrome fixture versions describe the control actually
recorded, not a promise that every fixture was refreshed for 0.8.10.

Earlier consolidation and release history: [root changelog](../../CHANGELOG.md).
