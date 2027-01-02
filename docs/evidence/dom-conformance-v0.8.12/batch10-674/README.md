# #674: exact percentage flex bases, first increment

This work does not complete #674. General grid placement, intrinsic/cyclic sizing,
generated-content auto height and general mixed formatting contexts remain open.

The first production change resolves literal percentage flex bases against the
whole definite inner main axis, before subtracting gutters for flex distribution.
The existing native layout solver already accepts these percentages; the old
capture certificate rejected every nonzero percentage. A real unit red records
`None` instead of `[25, 50]` for a 100px row with a 20px gutter.

The new resolver requires a definite literal axis and a finite nonnegative percentage.
Both original numeric literals must retain their f64 values when represented by native
f32, so a rounded near-boundary declaration cannot masquerade as an exact input.
It also requires a resolved basis no larger than 1,000,000px, exact 1/64px alignment, and equality
between f64 proof arithmetic and the native f32 evaluation. It does not round an
unproved value into acceptance. Pixel/auto/zero bases retain their old paths. The old literal-axis guard's lowercase
pixel-unit restriction is retained; this increment does not widen that syntax.

The surrounding proof still enforces cascade provenance, full styled ancestry,
item/source order, bounded item count, edge-free sizing, and its existing factor,
minimum, alignment, transform, visibility and descendant restrictions. Parent
min/max sizing and padding/borders remain rejected. Border-box sizing with no
edges leaves the used inner axis unchanged. Flex/grid ancestor contexts are not
silently inferred. Wrapping still rejects nonzero percentages before line-group
allocation. Columns transpose axes, so definite column siblings also need controls;
positive percentage bases on transformed column owners remain rejected by the
existing column-item guard. Indefinite column main axes remain rejected.

Hosts must collect styles and source identity for one coherent live presentation,
prove no generated content from all applicable style origins, and invalidate styles
and snapshots together. A font-value mutation test is not a proof of same-value
font/resource freshness. These definite empty boxes do not measure text. Retaining
both old styles and old snapshots cannot establish freshness after a host mutation.

## Controls and status

The initial source received a real red, then four new passing unit/live tests,
including 256 independent Chrome 158 geometry/percentage/scroll/clip/hit cases.
Four retained related tests also passed, including 922 old literal flex controls.
Exact raw logs and the initial four-file source receipt are under the worktree's
`.evidence/batch10-674/`. That first validated snapshot is distinct from later drafts.

The second validated snapshot has six passing percentage unit/live tests, including
280 independent Chrome controls. These add definite-column-sibling controls,
edge-free border-box positives, clamped/edged/nested-context negatives and actual
composed child-order recapture. Measured changed production unit line/branch
coverage and strict Clippy remain pending.

A relevant original WPT battery preserves 16 complete source files and two complete
references at WPT revision `e4262470e942d456c363f674c6b5eec749845aca`:
`flex-basis-001` through `008`, `flex-shrink-001/002`, `flex-grow-002`,
`gap-011` through `014`, and `flex-direction-row-reverse`. Source/resource hashes
are in `crates/turbo-dom-raster/tests/fixtures/wpt-flex-basis/manifest.json`.
Every source matched its independent Chrome reference over all 960,000 pixels.
XHTML references were served as `application/xhtml+xml`, not HTML `setContent`.
All inputs used CSS1Compat and an HTML doctype. The collector rejected active
scripts, images, font-face declarations and resource URLs; no external request
occurred. CDP recorded actual Times-Roman/Times-Bold usage and loaded font status.
The separate font-resource audit records the Times collection SHA and SFNT names.

The actual native-source run retained all 16 stronger cross-engine failures.
Nine share a 4,004-pixel caption/vertical-offset difference. Six expose genuine
flex sizing errors: basis-002/005/006, shrink-001/002 and gap-013. Row-reverse
source/reference matches on the same engine, while its stronger Chrome comparison
fails on 17,448 pixels. These observations do not establish a font-only cause or
justify an automatic XFAIL. All full pixels and raw outputs remain retained.

A new source draft separates intrinsic flex content from preferred-size
contributions. Independent Chrome used-main-axis controls cover all original 16
sources plus six authored min/max, child-content, replaced-canvas and grid guards.
These geometry controls isolate sizing; they do not replace full reftest pixels.
The draft also admits stylesheet CDATA from actual XML trees without rewriting
references, changing DOCTYPE/MIME, or copying whole trees. Real XML Text/CDATA order,
comments and HTML retention have authored unit controls. Native, browser-env
Chrome/Spec and npm native/WASM × Chrome/Spec paths retain original relations and
stronger cross-engine failures separately. New paths are not yet native-validated.
No live browser-env/npm geometry or whole-WPT success is claimed.
These CSS cases receive zero credit toward the separate DOM expansion count.

## Remaining work, in engine order

`safe_grid_item` rejects general item placement, while the certified grid-row
profile assigns widths/heights under a bounded auto-placement model. General
spans/named lines/auto-repeat must bind actual resolved item areas and track sizes
to the same source capture. Removing the placement guard alone would not prove it.

`literal_flex_inputs`, the automatic-minimum helpers, and wrapping profiles still
exclude general content bases, variable-dependent evidence, arbitrary order,
nested/mixed contexts and values outside exact finite bounds. Increasing a count
limit alone is not a layout proof.

Auto-height/generated-content and changing font/resource metrics need genuine
rendered provenance and used-size evidence. The no-generated-content API cannot
be relabeled as evidence for generated boxes. Existing vertical/transform work
belongs to the separate #668 lane. No guest geometry/prototype patch, generated
DOM node, SDK update, V8 fork or consumer dependency change is included here.
