# Owned component scenes

`PreparedPaintScene` retains one full-context `LayoutSnapshot`, immutable decoded
image/canvas pixels and all captured shadow layers. Text fragments retain their
font programs. There is no global scene cache or live DOM dependency.

`PreparedScreenshot::new` keeps its existing independent HTML screenshot behavior.
The additive `PreparedPaintScene::from_html` prepares an independent HTML document
with source identities. It does not recover shadow content from serialized HTML.
Nonempty `ScreenshotOptions.masks` are explicitly rejected with a typed
`UnsupportedCaptureOption` error instead of discarding privacy/redaction overlays;
legacy `PreparedScreenshot::new` retains its mask behavior. Output dimensions,
background and scale remain explicit parameters of the paint methods.
`scene.screenshot(width, height, background, scale)` prepares a whole-scene raster
or SVG convenience view without another layout or resource decode.

A native embedder can use `from_styled` with its fully styled whole-scene forest,
complete source identities, layout inputs and owned decoded pixels. Alternatively
it can transfer `snapshot_html_styled_tree_with_paint` plus resources to `new`.
Ordinary geometry-only snapshot APIs retain no paint evidence and selected paint
fails closed. No caller Boolean or `Fragment` inspection certifies effects.

```rust,ignore
let scene = PreparedPaintScene::from_html(
    "<body style='margin:0'><div style='width:20px;height:10px;background:red'></div></body>",
    "", viewport, &images, &options,
)?;
// Paths index the captured styled forest, including text nodes, not selectors.
// Inspect scene.layout().sources() to obtain the exact path or SourceId.
let source = scene.source_at_path(&[0, 1, 0])?;
let selected = scene.select(&source)?;
let page_aligned = scene.component_rgba(&selected, viewport, 1.0)?;
let anchored = scene.component_region(&selected, viewport, anchor_rect, 1.0)?;
```

For both an open host and a host with an embedder-owned closed root, the native
capture API is the same:

```rust,ignore
let scene = PreparedPaintScene::from_composed_styled(
    &whole_composed_styled_forest, &complete_source_identities,
    &[host_source_id], &layout_inputs, owned_decoded_pixels,
)?;
let host = scene.composed_host(host_source_id)?;
let selected = scene.select(&host)?;
let image = scene.component_rgba(&selected, viewport, scale)?;
```

The embedder must already own access to the closed root, capture assigned slots
and nested scopes, resolve inherited/custom properties, and include ancestors and
siblings that affect layout. This API grants no closed-root access and takes no
raw ShadowRoot handle. A root is not assigned a synthetic box. Selecting the host
includes its captured composed descendants; it does not imply a visual-bounds
union or an invented ShadowRoot border box.

Selected paint walks the original whole-scene context schedule. It suppresses
unrelated and ancestor **own** paint while retaining ancestor transforms, clips
and opacity groups, and records promoted/split/anonymous fragment provenance.
Backdrop/filter/blend/mask and other known unsupported effects refuse selection.
The transform certificate currently admits only a single fully consumed finite
2D function; 3D, multiple-function lists, independent transforms and unsupported
paint containment fail closed. Unclassified native presentation-context evidence
also refuses selection. The
capability proof is scoped to the native modeled paint effects, not browser or
pixel parity. Native captures are responsible for the completeness of their input
forest; a detached forest is an independent scene, not an in-page optimization.

Output alignment is explicit. `component_rgba` paints onto a transparent page-sized
canvas. `component_region` suppresses neighbors first, then clips a requested page
rectangle and returns its device-pixel origin alongside anchored pixels. This is
different from `PreparedScreenshot::region`, which includes all overlapping page
paint. Shadow/overflow expansion is included where it falls within the explicit
page canvas/anchor; no automatic visual-bounds expansion is promised. Zero-fragment
sources yield transparent pixels; a missing source is an error.

`component_pixel_differences` paints the whole native scene and a counterfactual
with a selected subtree's own paint suppressed, then returns premultiplied RGBA
at requested device pixels. It retains the full context schedule, clips and
opacity groups. An unchanged pixel does not prove invisibility: a source may
paint the same color as its background. Results are native output comparisons,
not browser parity or pixel ownership. The call accepts at most 1,024 samples,
4,096 fragments and 262,144 device pixels and uses component-paint admission.

Tokens from another scene are foreign even if their numeric SourceId matches.
An old immutable scene and its tokens remain valid after the live document changes
or a replacement capture removes that source. This is deliberately not a live-node
lifetime. A screenshot convenience view owns its retained resources and remains
valid when the original scene and caller inputs are dropped.

The focused gates passed 31 raster scene/alias/Chrome tests, eight public
paint-metadata controls and 84 affected layout controls (including four independent
containing-block controls) on Rust 1.98.0 with one Cargo job/test thread. All earlier fixture failures, capability/resource
RED runs and native coordinate RED runs remain under
`/private/tmp/raster-component-scene-evidence`.

The fresh independent Chrome Stable 158.0.8127.88 recording compares six text-free
cases: static and positioned flex-item inverses, a transformed static flex item,
an ordinary static block inverse, and open/closed hosts with nested opposite-mode
roots and slot-assigned content. The trusted test adapter retains closed roots at
creation, traverses the actual composed tree, and captures computed style/source
identities. Visibility-only own-paint isolation leaves geometry unchanged; it is
not a locator crop. Sixty interior RGBA observations and 28 border boxes match
native output. This is scoped fixture evidence, not universal pixel or live V8
consumer parity. The collector verifies official current Stable metadata, the
executable hash, runtime identity and source hashes before recording.

The control exposed a native coordinate defect: locally laying out a static flex
item and translating its complete subtree afterward also moved absolute
descendants owned by an outer containing block. The separable layout correction
uses global placement and preserves legitimate positioned/transformed item
containing blocks. Relative-item and ordinary-block inverses remain controls.

Component admission additionally consults existing captured unsupported native
inline/SVG geometry flags, including when the requested source appears unrelated.
It returns a typed `UnsupportedNativeGeometry` refusal without recomputation or
assuming independence. Existing whole-scene legacy convenience behavior remains
unchanged.

Coverage counts in this section are historical reported values. They are not
accepted final coverage after the confirmed LLVM mapper false pass. Final
corrected-tool layout/raster measurements, including the timed-out AVIF coverage
lane, remain pending. See the [coverage closeout status](../../docs/RELEASE-v0.8.11.md#coverage-closeout-status).

The earlier component-scene integration report recorded 532 passing default
raster tests and 4,217/4,217 covered lines (100%, unchanged floor), plus 1,310
passing default layout tests and 20,142/20,182 covered lines (99.8018%, unchanged
99.8% floor), including
134/134 lines in the new paint-metadata module. All-target strict Clippy, package
format checks and configured Rust/JS complexity checks passed. At that checkpoint, the workspace-wide
format check reported a pre-existing browser-environment test formatting
difference outside these changes. Combined AVIF/JXL feature compilation and all
31 new scene/alias/Chrome controls also passed on Rust 1.98.0. This bounded gate
does not run the corrupt-file corpus; full AVIF corpus acceptance remains separate
and is not established by these results.


### Measured operation receipts

Run `cargo run -p turbo-dom-raster --example component_work` for an executable
prepare → select → full/selected paint → crop example. Additive `*_with_work`
methods return `SceneWork<T>` with work performed by that successful call alone.
Preparation counts entry into the actual full-context styled snapshot/layout
operation once; it does not count recursive layout internals. Importing a
`LayoutSnapshot` reports zero capture work rather than attributing the caller's
previous layout. Painting and region capture report zero new capture work.

`paint_calls` counts actual primary raster invocations after canvas allocation;
`paint_canvas_pixels` records their page-sized canvas area, excluding temporary
layers. `scheduled_fragment_visits` counts scene-schedule dispatches before opacity
rejection. `own_paint_visits` counts actual own-content dispatches after selection
and clipping, including generated tile content, transparent content and markers.
Generated tiles use resource-only inputs with the same local collector, so own
visits may exceed scheduled visits. Neither count denotes changed pixels or
primitive drawing calls. `copy_calls`, `copied_pixels` and `copied_bytes` record
successful output copies. Selected region capture still paints the complete page
canvas before copying the clipped region; an empty intersection skips both.
No receipt is returned on error. Existing methods retain unmeasured no-op hooks,
with no process-global counters or per-fragment instrumentation allocation.

### Acceptance map

The executable examples are `examples/component_work.rs` for a light-DOM scene
and `examples/composed_component.rs` for the trusted composed capture boundary.
The latter runs the same API for open and closed host inputs; it does not create
or access a guest ShadowRoot. Actual slot assignment and nested open/closed root
capture are independently exercised by the source-hashed Chrome collector and
`tests/component_scene_chrome.rs`.

| Contract | Offline control |
| --- | --- |
| Sibling flex sizing and own-paint suppression | `component_scene.rs`, `component_scene_chrome.rs` |
| Inherited custom properties and sibling grid auto-track sizing | `component_scene_context.rs` |
| Ancestor transform, clip, opacity, promoted descendants and overflow shadows | `component_scene.rs` |
| Split-inline/table aliases and all retained shadow layers | `component_scene_aliases.rs` |
| Foreign tokens, missing/replaced sources, zero fragments and immutable old captures | `component_scene.rs`, `component_scene_context.rs` |
| Owned image/canvas pixels, malformed resource rejection and unsupported effects | `component_scene.rs`, `scene_work.rs` |
| Real prepare, scheduled/own paint and output-copy counts, including empty regions | `scene_work.rs` |

The counters implementation is identical to the scoped CI graft
`05dd8460a7838d4b0d95b046be60d08e3f6f835f`. The
[partial raster run](https://github.com/miaskiewicz/turbo-dom/actions/runs/46400462256)
reported passing Linux strict Clippy/tests for default, AVIF and JXL, and
reported these line counts against unchanged 100% coverage floors: default 4,336/4,336, AVIF 4,476/4,476 and JXL 4,362/4,362 lines.
This is raster-scoped evidence; unrelated workflow jobs were intentionally
skipped. It does not establish an npm raster API, independent component layout,
universal browser pixels, or acceptance of a later efficient-window backend.

The earlier release-based acceptance follow-up added only tests, documentation
and the composed example. Its 42 focused scene/alias/Chrome/context/work controls
passed at that checkpoint; the three additional context controls explicitly test inherited CSS
variables, sibling-dependent grid track placement and source removal in a new
capture while an owned older scene remains usable.
At that checkpoint, the release-based default suite passed 543 tests with no failures or ignores;
all-target strict Clippy, raster formatting and the configured CC9 check passed.
Both executable examples ran successfully. These final tests reuse the identical
covered production implementation above; they introduce no new layout or painter
code and do not replace the separate efficient-region acceptance.

The retained six-case Chrome control remains an exact historical Stable
158.0.8127.88 / V8 15.8.62.31 recording. No browser is launched by offline tests.
Any new recording must independently check current official Stable metadata and
binary identity before capture; historical fixture identities must not be relabeled.

`component_alpha_coverage` paints the selected component on the explicit
transparent page canvas, keeping ancestor clips and group opacity. It reports
exact native device-pixel counts with nonzero alpha and alpha 255, the sum of
8-bit alpha samples, and tight half-open nonzero bounds. The query accepts at
most 4,096 fragments and 262,144 device pixels and uses the same scene-token
and supported-paint checks as component rendering. It does not allocate a
second RGBA copy or read a live tree.

This is selected-paint coverage, not full-scene visibility or occlusion. Other
paint is omitted. A fully covered component and an uncovered same-color
component can both have positive selected alpha and zero counterfactual output
difference. Combining these two measurements does not resolve that ambiguity.
The pinned Chrome control covers integer rectangular clipping, ancestor group
opacity, and transparent paint; general browser pixel parity remains unproved.

`component_opaque_occlusion_samples` gives a narrow positive native overwrite
certificate. It accepts only flat solid box paint: no clips, transforms, group
opacity, rounded corners, borders, shadows, gradients, translucent fills, text,
images or tiles. At most 32 fragments, 128 samples and 65,536 device pixels are
accepted. An actual painter hook records own-fragment dispatch order. Each
candidate covering fragment after every selected dispatch is independently
painted on a transparent page canvas. A sample gets a witness only when selected
paint has nonzero alpha, this one later opaque fill produces alpha 255, and the
full native pixel equals its counterfactual without selected paint.

The returned witness names the covering native fragment and its recorded source
(or no source for an anonymous fragment). It proves selected native paint was
overwritten at that device sample. It does not name a universal final pixel
owner: still later partially covered edges can change the final color. A missing
witness is inconclusive; equal-color output alone cannot create a certificate.
The original scene remains immutable; no live DOM reads or detached relayout
occur. Chrome controls cover a later opaque sibling, an uncovered equal-color
component, and a DOM-later sibling that actually paints earlier due to z-index.
General CSS/frame completeness, live host freshness, other compositing effects
and occlusion away from the supplied samples remain outside this query.

`component_clipped_affine_opaque_occlusion_samples` keeps the same bounded
sampled overwrite rule and records `ClippedAffineSolidBoxes` as its admission
profile. It additionally accepts native rectangular/rounded clips, rounded
single-color fills, and bounded nonsingular affine transforms. Independent
single-fill replay retains the original ancestor transforms and clip schedule.
An output alpha of 255 can occur only where the opaque fill and every retained
mask fully cover that device sample. Later SourceOver paint cannot restore the
selected paint that this fill overwrote. The full/counterfactual equality check
still fails closed if that invariant disagrees with actual native pixels.

The original plain-box entry point keeps its narrower profile. Both reject
opacity groups, translucent fills, borders, shadows, gradients and non-box
content. The added profile requires finite clip geometry/radii within 131,072
CSS pixels and captured world matrices with linear coefficients at most 16,
translations at most 131,072 and absolute determinant at least 1/4,096. Existing
private paint metadata rejects unsupported CSS, vector clips and 3D transforms.
Chrome controls cover rounded single fills, rounded overflow clips, affine
fills and affine rounded overflow clips at interior and excluded sample points.
This remains native sampled overwrite evidence, not complete browser/frame
occlusion or a universal final-pixel ownership map.

`component_vector_opaque_occlusion_samples` adds the separate
`VectorClippedAffineSolidBoxes` profile. Its receipt wraps the existing sampled
occlusion evidence and retains actual native mask points, aligned cubic controls,
contour starts, fill rule and source/fragment provenance in owner border-box
coordinates. No curve flattening or bounding-rectangle coverage estimate is used.
All full, without-selected, isolated-selected and one-fill witness paints receive
the same original private native polygon/path sidecars.

This entry requires complete private vector source evidence and permits only
`clip-path` among otherwise unsupported paint declarations. It refuses missing or
ambiguous reference boxes, unresolvable paths, approximate arcs, other effects,
non-box/multiple-primitive paint and opacity/translucency as before. Before
resolving inputs it caps all native masks together at 64 knots and 16 contours;
resolved points and controls must be finite and within 131,072 CSS pixels. A
nonempty native vector sidecar is required. The previous two entry points keep
their original admission and receipt types.

Fresh pinned Chrome controls cover a concave polygon, an even-odd hole, a genuine
cubic path, and an affine even-odd hole. Native full and counterfactual pixels
match at the declared samples; source/reference proof comes from the original
immutable static HTML capture. This does not certify live tree capture, frame
freshness, arbitrary CSS/browser compositing, unsampled occlusion or universal
pixel ownership. Approximate arcs and other compositing profiles remain open.

`component_translucent_solid_opaque_occlusion_samples` adds the separate
`TranslucentSolidBoxes` profile for arbitrary captured RGBA solid backgrounds.
It retains bounded affine/rounded clips and refuses opacity groups, vector
masks and multiple-primitive paint. Only a later fill whose original alpha is
255 can be a witness, and its independent replay must still have alpha 255 at
the sample. Translucent fills before or after that witness use SourceOver and
cannot restore selected paint that the opaque fill erased. Still later paint
can change the final color, so the witness remains an overwrite source rather
than a universal final-pixel owner.

Neither zero counterfactual difference nor aggregate alpha 255 from several
near-opaque fills creates a certificate. Fresh Chrome controls include these
negative cases, translucent selected paint, a translucent cover alone, and
translucent paint after a genuine opaque witness. Existing profiles keep their
prior rejection of translucent fills.

These controls exposed a one-byte low-precision SourceOver bias for stacked
half-alpha solid colors (native blue 64 versus Chrome blue 63). Nonzero nonopaque
solid colors now use tiny-skia's high-quality float pipeline; opaque solid
colors keep the prior pipeline. Exact Chrome parity is tested for the declared
samples, not asserted for all colors, masks or compositing contexts.

`component_group_solid_opaque_occlusion_samples` adds the separate
`GroupSolidBoxes` profile and returns actual native own-paint, opacity-group
begin and completed-composite events. The begin hook runs immediately before
the native layer paint; the composite hook runs only after its SourceOver blend
returns. Own events retain the actual active opacity-group stack. Existing
untraced paint routes use default no-op hooks.

The profile accepts solid RGBA backgrounds with bounded affine/rounded clips,
at most 32 fragments, 8 positive non-unit opacity groups, 128 samples and 65,536
device pixels. A witness must paint outside every non-unit opacity group and
after all selected dispatches **and** every enclosing selected group composite.
It still requires an original opaque single fill, independent replay alpha 255,
nonzero selected alpha, and equal full/counterfactual pixels at the sample.
Vector masks, borders, shadows, gradients and other paint remain unsupported.

This deliberately leaves cover within a faded group inconclusive. A near-opaque
group can quantize its replay alpha to 255 without becoming an eligible witness.
Fresh Chrome controls cover selected and nested groups with an external opaque
cover, an opaque cover inside a group, a near-opaque group, and shared root
opacity. Completed blend chronology is evidence about this immutable native
scene, not live frame freshness, universal pixel ownership or browser parity
away from the declared samples.

`component_inner_group_opaque_occlusion_samples` proves a narrower, explicitly
labelled overwrite inside a shared native opacity buffer. Every selected own
paint's actual group stack must start with the witness's nonempty group stack.
The witness must follow all selected own paints and all deeper selected group
composites. This admits an opaque cover in a shared faded group, including a
cover after a deeper selected subgroup has completed. A cover in a different
faded subgroup remains inconclusive, even when byte rounding makes the original
full and without-selected pixels equal.

The diagnostic one-fill replay keeps original group creation, stacking order,
layer bounds, scratch origins, transforms and clips. It neutralizes only each
original positive group's final blend alpha. It does not change captured CSS or
skip opacity-layer allocation. The witness labels its resulting alpha255 pixel
as `unattenuated_replay_rgba`, separately from original full/counterfactual pixels
and selected alpha. It is not original page opacity or a universal pixel owner.
The original opaque fill erases selected contributions in the shared buffer;
subsequent SourceOver group blends cannot restore them. Original native
full/counterfactual equality remains mandatory.

The original external-group API keeps its conservative admission and output.
The inner-group entry inherits the same solid-only, clip/affine and resource
caps (including eight positive groups), and still refuses vector/group mixtures,
borders, shadows, gradients and other paint. Fresh Chrome controls cover a
shared half-opacity group, shared root opacity, nested shared groups, a deeper
selected subgroup, and a different near-opaque cover subgroup. Original isolated
witness alpha remains below255 in the positive controls, while the separately
labelled replay coverage is255. Scope remains sampled native overwrite evidence;
full frame capture, live host authority and general pixel ownership stay open.
