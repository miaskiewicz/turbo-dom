# Static transformed fixed descendants

This is the focused producer fix for #693, separate from the general vertical,
3D and flex/grid profiles in #668/#674. No V8 fork or SDK changes are made.
Downstream Surf addon/shim acceptance is still pending; this record does not
claim that issue closure or a complete release validation has happened.

Producer feature commit: c326da81e0f2ede1c93d4a07be38d2e19f654b9c.
Strict layout/raster all-target Clippy and browser-env library Clippy pass.
The normal commit hook reports 2,816 passing tests, zero failures, seven existing
optional skips and two existing TODOs; runtime line/function coverage is 100%,
with 97.52% branch coverage. The final raster controls have 15 cases. Three
focused layout units, two raster units and the native WPT unit pass; 82 nearby
live scroll/hit/clip and refusal regression units pass on the changed source.

Static layout now records the same recognized transformed containing block as
live layout. Its padding-box position includes the positioned ancestor's origin.
Static declared/percentage height resolution is retained; live auto-height
refinement keeps its existing path. The screenshot is not shifted after painting.

The independent original WPT tests exposed a second bug: delayed absolute-child
layout appended an earlier red box after its later fixed green sibling. Delayed
children now record their fragment slots and merge back in linear time. This
preserves anonymous/native top-layer ordering without assuming monotonic box IDs
or sorting the full fragment list. The initial node-ID insertion idea was rejected
during review before acceptance.

The pinned Chrome 158.0.8127.88 controls cover the exact reported input,
translation, scaling, identity/no transform, nested owners, border/padding,
clipping, unrelated blue nodes, style changes, bottom anchoring and declared,
percentage and auto heights. The focused unit tests also preserve live behavior
and explicit unsupported-profile errors. Static markup capture has no mutable
element-scroll-offset input; the separate current-source live scroll/hit/clip
regression checks are not claimed as static scrolled-markup pixel support.

Real unit branch instrumentation measures 28/28 changed executable production
lines and 8/8 mapped branch outcomes in layout/block.rs. No production exclusions
or threshold changes are used. Test-only modules are not shipped. MC/DC is not
measured; LLVM regions are not used as a branch proxy. The exact layout source
hash and raw maps are retained. No later layout production edits were made.

Two unmodified upstream reftests are pinned at WPT revision
e4262470e942d456c363f674c6b5eec749845aca:
`css/css-transforms/transform-containing-block-dynamic-1a.html` and
`transform-containing-block-dynamic-1b.html`, with their original reference.
Chrome executes the original scripts and requires identical complete screenshots.
Rust browser-env executes those scripts in each of its two modes, then sends the
actual DOM snapshot through screenshot_png and compares the complete bitmap with
the reference. The npm native/WASM parsers each run both modes in fresh owned
globals; their real snapshots are painted by the current native visual_diff
example and require zero changed pixels. A forced one-pixel shift must differ.
These checks do not claim npm live-layout parity. The two CSS reftests give zero
credit toward the later 200+ additional DOM-only variants.

Reproduce the npm bridge after building the existing raster example:

```sh
cargo build -p turbo-dom-raster --example visual_diff
npm run conformance:fixed-origin -- \
  --raster /absolute/path/to/visual_diff \
  --raster-sha256 ACTUAL_EXECUTABLE_SHA256 --out /fresh/output/directory
```

The focused Rust filters are `fixed_static_origin` in layout/raster, and
`fixed_static_origin_original_wpt` in browser-env (host-internals,test-support).
Earlier compile/fixture failures are retained as failures, including the real
original-WPT red/green layering mismatch. No original assertion is filtered or
rewritten.
