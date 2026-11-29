# Producer V8 live-DOM mutation and render parity path

This is a source review and proposed implementation, not a new parity pass.
No Surf app, fixture or service is needed for the producer path.

## Direct native geometry after guest mutation

`turbo-dom-browser-env` owns the actual rtdom `Tree` behind V8 wrappers. The
host-only seam in [`host_internals.rs`](../../../crates/turbo-dom-browser-env/src/host_internals.rs)
provides `enter_document_of`, `with_tree`, `handle_of`, `current_document_id`,
`style_revisions`, and `cascade_policy`. The binding's public
`browser_env::install_independent_html` creates a per-context document. The V8
setup and isolated context lifetime pattern are in
[`host_internals_api.rs`](../../../crates/turbo-dom-browser-env/tests/host_internals_api.rs).
Guest code must execute in the actual built Chrome-matched V8 isolate and each
mutation must be observed before layout is requested.

[`live.rs`](../../../crates/turbo-dom-layout/src/live.rs) accepts the borrowed
native Tree directly as `LiveTree`, captures source identities and then computes
`LayoutSnapshot`. The existing standalone Rust blueprint
[`quirks_viewport_chrome.rs`](../../../crates/turbo-dom-layout/tests/quirks_viewport_chrome.rs)
constructs a child provider, prematches UA and author selectors, calls
`live::capture` and `live::snapshot`, and obtains actual box geometry through
`cssom_view::metrics::element_geometry`. Adapt that code to a V8-created Tree,
using `live::source_id(document_id, handle)` for each selected element.

A bounded first control should use light DOM, explicit inline lengths and opaque
solid colors, with a fixed viewport and no external resources or shadow roots:

1. Install one HTML document, assert the actual V8 runtime identity, execute the
   shared JS mutation probe, and retain native handles for the requested targets.
2. Enter the owning document. Prepare any `cascade_policy`, style revision and
   composed-child information **outside** the `with_tree` borrow. Under the
   borrow, use a `tree.children` map for this explicitly light-DOM-only control;
   construct `PreMatched` UA/author rules using `LiveNavigator`, and feed inline
   declarations plus `cascade_policy.inline_overrides` into `LiveStyle`.
   `with_tree` must not reenter the binding or V8; collecting wrappers or calling
   `host_composed_children` inside it is invalid.
3. Record the document identity, tree version, CSSOM/live-state revisions and
   viewport before the capture; require them to remain stable across capture and
   snapshot. Fail closed on missing source IDs, errors or changed versions. Do not
   lower `live` node/text/attribute/declaration budgets or reuse stale snapshots.
4. Compare every target's measured native box to a fresh, independently recorded
   Chrome Stable control with the existing <=0.01 CSS-pixel geometry tolerance.
   Include baseline, set/remove inline attribute, `style` property update, append,
   remove/reinsert and an unrelated sibling mutation. Keep explicit stale-cache and
   no-mutation controls; require a changed result for a geometry-changing mutation
   so identical fallback output cannot pass. Report each case and delta.

For later shadow/slotted cases, `host_composed_children` needs a first pass over
wrappers **outside** the Tree borrow and an owned handle-to-children map. Scope
provenance, selector matching, stylesheet/CSSOM policy and mutation revisions
must all be supplied accurately. The restricted light-DOM result must not be
presented as full CSSOM, shadow or real iframe parity.

## Pixels: current boundary

The public raster screenshot APIs accept HTML strings; `paint_png` and its asset
plumbing are private. `LayoutSnapshot::galley()` exposes the live fragment tree,
but there is no current public API to paint that galley with the same image,
background, stacking and mask policy as `screenshot_png_with_opts`. A serializing
fallback via `browser_env::document_html` followed by the existing static
screenshot can test **V8 mutation → serialized HTML → static raster**, for
explicitly round-trippable light-DOM cases. It is not direct live-tree painting
and loses CSSOM/IDL/shadow and other state; restrict and label it accordingly.

For genuine live-tree pixel comparison, add a small producer-owned host API that
paints a `LayoutSnapshot`/galley using the raster crate's existing `paint_png`
pipeline and the same `ScreenshotOptions`, resource admission, background and
stacking inputs. Reject unsupported resources/state rather than silently omitting
them. Then compare sampled opaque RGB to newly recorded Chrome PNG pixels at the
same points with the existing budgets and preserve screenshot/source hashes.
Do not claim that static serialization or pixel samples prove complete rendering.

## Oracle and gates

Build a separate recorder by extending the reviewed
[`render/chrome-stable-paint.mjs`](../render/chrome-stable-paint.mjs) pattern:
explicit pinned executable and output, `wx`/new-directory behavior, actual CDP
Chrome/V8 identity, recorded launch flags, verified fixture-font bytes, viewport,
DPR, collector/probe/input and screenshot hashes. A single shared mutation probe
must drive Chrome and producer tests, and controls must distinguish each phase.
Recheck official desktop Stable immediately before recording; keep all earlier
Chrome 156/158 controls and failed attempts. Use a process-local network boundary,
not request interception alone. Independently verify producer artifact/runtime
identity and source commit, run negative controls, and repeat on the final committed
source graph. Report direct live geometry, serialized static pixels and any future
native live-galley pixels as separate results.
