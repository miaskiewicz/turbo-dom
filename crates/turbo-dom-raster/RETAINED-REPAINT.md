# Retained repaint (v0.8.8)

`RetainedRenderer` keeps a committed straight-alpha RGBA8 frame and an immutable,
fully prepared scene. `present` compares the complete old and new paint inputs.
`changed_roots` are validated scene tokens, never a proof that other nodes stayed
unchanged. Full style/layout happens **before** presentation, through the existing
prepared-scene bridge. This API does not provide incremental style or layout.

## Use

```rust
use std::rc::Rc;
use turbo_dom_layout::Rgba;
use turbo_dom_raster::{
    CanvasDescriptor, PreparedScene, RetainedRenderConfig, RetainedRenderer,
    SceneOwner, UpdateRequest,
};

// Keep one owner for all captures from this document. `scene` is an immutable
// Rc<PreparedPaintScene> from from_html/from_styled/from_composed_styled.
fn show(scene: Rc<turbo_dom_raster::PreparedPaintScene>) -> Result<(), Box<dyn std::error::Error>> {
let owner = SceneOwner::new();
let canvas = CanvasDescriptor {
    width: 800, height: 600, scale: 1.0,
    background: Rgba { r: 255, g: 255, b: 255, a: 255 },
};
let mut renderer = RetainedRenderer::new(RetainedRenderConfig::default())?;
let capture = PreparedScene::new(&owner, scene, canvas)?;
let request = UpdateRequest { expected_base: renderer.revision(), ..Default::default() };
let outcome = renderer.present(capture, &request)?;
let _ = outcome;
Ok(())
}
```

Prepare a new complete scene after mutations, reuse the owner, and pass the last
successful revision as `expected_base`. Returned `SceneRevision` fields are
private. A token from another renderer, a previous generation, or before `reset`
is rejected. Immutable old captures can be presented again with a current base;
this is an explicit rollback, never an implicit cache hit. Source hints may refer
to the old or next capture; unrelated tokens are errors, including on no-op calls.

The renderer and scenes are single-thread-owned (`Rc`, not `Send`). Clients must
serialize access. `CancellationToken` can be cloned to another thread. Cancellation
is checked before preparation, between tile paints and before commit. No JS,
events, microtasks or animation clocks run during presentation.

## Damage, fallback and output

The first presentation is full. Local box/background/border/gradient/image-placement
edits with unchanged topology and simple paint contexts can repaint bounded tiles.
Every old/new item is compared, including changes caused by inheritance, selectors,
flex/grid movement and a captured composed tree. Old **and** new bounds seed damage.
Damage includes antialias fringe; unchanged contributors are replayed in original
context order over a fresh region background. Changed nodes are not overlaid on
stale pixels. Outside returned dirty rectangles, retained bytes are left untouched.

This first release conservatively requests full repaint for topology changes,
changed image/shadow resources, changed text/tile/rule ink, unclassified effects,
transforms, clipping, opacity groups, context reordering, or damage covering every
tile. Such captures still match a fresh native render via full fallback. This does
not imply browser support for effects the synthetic painter does not model. Raw
snapshots without private effect evidence cannot authorize incremental painting.
Composed/shadow inputs still require the existing trusted complete-capture bridge;
the renderer does not grant access to closed guest roots or invent shadow boxes.

`FallbackPolicy::AllowFullRepaint` is the default.
`ReturnNeedsFullRepaint` returns a typed reason **without** changing the retained
scene, pixels or revision. Invalid inputs, resource/size limits, paint failures and
cancellation are errors; they also preserve the old frame. A successful no-op
advances the revision to acknowledge the next immutable scene, emits no tiles and
performs no paint. Resources remain owned until replacement/reset/drop.

Each `RgbaTile` contains tightly packed top-left-origin **straight-alpha** RGBA8.
Stride is `width * 4`. Color bytes use the existing native painter's sRGB convention;
no color conversion occurs. Bounds are half-open device rectangles. Damage rounds
outward, clips to the canvas and expands to a deterministic row-major tile grid.
Tiles never overlap. Apply them by **replacing** bytes, not source-over blending.
`PaintMode::Full` means replace/resize the client canvas, then copy its single tile.
It covers viewport, scale/DPR and canvas-background changes. For `Incremental`,
copy each tile onto the prior frame. No full frame readback/copy is needed to return
an incremental delta. `readback` is an explicit bounded copy for clients that need it.
Many disjoint regions repeat scene scheduling, so not every mutation is cheaper
than full paint; work counters expose that cost.

## Work and limits

`RenderWorkStats` reports examined items, scheduled/own paint dispatches, damaged
pixels, reused grid tiles, output bytes and peak region-painter payload. Paint
canvas area is canonical geometry, **not** allocated storage or changed pixels.
Capture/layout counters are zero during presentation; preparation costs must be
reported separately. A full repaint followed by diffing is never labeled incremental.
Equality uses actual paint values and font bytes/indexes, not Debug strings, lossy
hashes, TTLs or document versions.

Configuration separately limits retained frame bytes, total delta bytes, paint/resource
payload (including glyph, gradient and text buffers), scene item count and tile count. Font programs are counted once
per shared buffer per scene. Two immutable scenes may coexist during an update;
each is admitted separately. During a full transaction the previous frame, a new
frame copy and returned tile may coexist. Incremental transactions stage only new
tiles before patching the retained frame. The region painter retains its existing
256 MiB temporary-work ceiling. These are payload budgets, not a process-RSS cap;
caller-owned snapshot metadata, font shaping caches and allocator overhead remain
outside the pixel limits. Fallible reservations are used for frame/output buffers.
No eviction silently invalidates a scene; supplying changed resources forces full
fallback. Reset releases this renderer's scene/resource references and pixels.

The deterministic `tests/retained.rs` corpus applies returned tiles and compares
whole frames byte-for-byte with independent fresh native full paints at each step.
It also reuses recorded Chrome 158 solid-overlap controls. These scoped controls do
not establish general browser pixel parity or a whole-consumer speed improvement.
