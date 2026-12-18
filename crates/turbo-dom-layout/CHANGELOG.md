# turbo-dom-layout changelog

Selected crate changes backfilled from the repository release history. Omitted versions do not imply no changes. Dates and the complete cross-crate history remain in the [root changelog](../../CHANGELOG.md). Release entries describe source changes; registry availability is established by the publishing workflow.

## [0.8.11] - Unreleased

- Avoid splitting words that need no split, reuse run-local space and pair advances, and reuse eligible computed styles within a cascade. Cache admission retains font, spacing, namespace and style boundaries. The [release notes](../../docs/RELEASE-v0.8.11.md#native-layout-performance) distinguish measured research gains, output parity and changed-code coverage from final release gates.

User-authorized coverage floors are 99.75% for default and all-features. Closeout uses
retained full reports plus focused proof, as requested, without full reruns.
Conditional projections are not fresh CI passes; see the [raw counts and
denominator limits](../../docs/RELEASE-v0.8.11.md#coverage-closeout-status).

The final family scope and later canvas/touch/npm binding changes are summarized
in the [release notes](../../docs/RELEASE-v0.8.11.md). Their host integration and
validation claims do not extend this crate's documented rendering or DOM contract.


- Cascade admitted literal flex shorthands through longhands, preserve later `flex-basis:auto` overrides and keep zero-percent basis indefinite in automatic-height columns.

- Extend source-proven fixed-owner profiles to selected inline flex/grid, wrapping/alignment, auto-height and explicit/implicit/repeated/fractional grid tracks; unsupported profiles still fail explicitly.
- Add native text/source records, coherent host-frame adapters and bounded affine/vector/cubic clip and scroll evidence. Individual point/geometry receipts are not complete visibility or pixel coverage.

- Resolve nested CSS variables, empty values, cycles and rollback before logical sizing. Variable computation is bounded; snapshots return `SnapshotError::VariableComputation` when computation cannot finish. This new public enum variant requires downstream exhaustive matches to add an arm.

- Resolve logical dimensions and insets, media preferences and bounded cascade-layer cases; fix viewport-relative root sizing.
- Support proven transformed fixed-owner block, flex and grid profiles and expose bounded layer/frame evidence. The host must supply the documented evidence and invalidate stale snapshots. General profiles remain in [#674](https://github.com/miaskiewicz/turbo-dom/issues/674) and [#668](https://github.com/miaskiewicz/turbo-dom/issues/668); wider frame and visibility evidence is in [#670](https://github.com/miaskiewicz/turbo-dom/issues/670).

The retained `1b6451543` runtime DOM measurement is not a layout validation. Exact-source rendering/platform and downstream checks remain pending; these changes do not claim general frame visibility or incremental layout. See the [release notes](../../docs/RELEASE-v0.8.11.md) for validation status and deferred work.

## 0.8.10 — 2026-12-09

- Memoize repeated space advance within a text-layout run. This does not change shaped glyphs, line breaks or font selection.
- Align the DOM-family dependency versions at 0.8.10. No new incremental-layout claim is made.

## 0.8.9

- Store cached shaped glyphs as `Arc<[ShapedGlyph]>` so a cache hit shares the immutable run instead of cloning every glyph.

## 0.8.8

- Resolve inherited percentage font sizes consistently for raster metadata and shadow layers.

## 0.8.7

- Honor `@font-face unicode-range`; hidden text does not spend the glyph allowance.
- Correct absolute flex percentage/checkbox geometry, scroll containment and hit-clip ownership; support proven zero-sized inner SVG metrics.
- Add `CascadeOrigin::Animation` and `CascadeOrigin::Transition`. Exhaustive matches must handle both. `Fragment` struct literals must supply `establishes_stacking_context`; `Fragment::new` initializes it.

## 0.8.6

- Correct grid baseline probes to use natural/max-content lines and the first text baseline, fixing the 0.8.5 wrapping regression.

## 0.8.5

- Correct empty auto-fit track gutters and flex row automatic content minimums.

## Earlier releases and consolidation

The 0.6.0 consolidation established this crate's place in the shared family.
Older API, CSS, layout and host integration work is retained in the root release
history; this backfill does not infer a feature's first release from its current
presence. Existing source examples below the README's upgrade notes describe
the current API, while Chrome fixture versions describe the control actually
recorded, not a promise that every fixture was refreshed for 0.8.10.

Earlier consolidation and release history: [root changelog](../../CHANGELOG.md).
