# turbo-dom-layout

The native **HTML/CSS layout engine** of turbo-dom. It covers:

- a style cascade over a turbo-dom `Tree`;
- box generation;
- block, inline, flex (taffy), grid and table layout into one galley of positioned
  `Fragment`s;
- fonts with shaping (rustybuzz) and per-character fallback;
- one shared image layer: sizing, PNG decode and SVG rasterization;
- CSSOM-View geometry over live snapshots.

It does no I/O and has no PDF or painting code.

## Release and upgrade notes

The 0.8.12 family continues the 0.8.11 canvas/touch integration and npm parity work.
Those bindings do not expand this crate's standalone contract. The
[release notes](../../docs/RELEASE-v0.8.12.md) separate final source changes,
known deferred issues and source-bound validation receipts.


The current API retains the earlier font `unicode-range`, grid baseline,
positioned flex geometry, scroll/hit-clip and stacking-context fixes. Since
0.8.7, exhaustive `CascadeOrigin` matches must handle `Animation` and
`Transition`; `Fragment` literals need `establishes_stacking_context` (or use
`Fragment::new`). Version 0.8.9 shares immutable shaped glyph runs via `Arc`;
0.8.10 memoizes repeated space advances within a run. Neither cache removes the
host's live-state, resource or geometry admission checks.

Version 0.8.11 also reduces repeated word splitting, reuses run-local text
advances and caches eligible styles within a cascade. These optimizations do not
add persistent incremental layout or change the public API. See the
[performance evidence and limits](../../docs/RELEASE-v0.8.12.md#native-layout-performance).

Version 0.8.11 adds logical sizing, bounded CSS variable computation and
source-proven transformed fixed-owner layout. Admitted profiles include inline
flex/grid owners, selected wrapping/alignment cases, automatic heights and bounded
explicit, implicit, repeated and fractional grid tracks. Literal flex shorthands
cascade through their longhands; automatic-height columns preserve an indefinite
zero-percent basis rather than treating it as a definite zero length. Unsupported profiles
still return `SnapshotError::UnsupportedFixedContainingBlock`; these paths require
host proof and invalidation on live changes. Layer APIs add native text/source
records, frame coordination/projection and bounded clip, scroll and point evidence.
Their per-API limits remain in force; none establishes general browser visibility.
`SnapshotError::VariableComputation` requires an arm in exhaustive Rust matches.
These bounded APIs do not establish complete frame visibility or incremental
layout. The [guarded `1b6451543` DOM measurement](../../docs/evidence/dom-conformance-v0.8.11/full-mode-1b6451543/README.md)
is a runtime DOM result, not a layout or frame-visibility certification.
Exact-source rendering/platform and downstream checks remain pending.

See the [crate changelog](CHANGELOG.md), [0.8.11 release notes](../../docs/RELEASE-v0.8.12.md)
and [0.8.11 migration guide](../../docs/MIGRATION-v0.8.11.md). Install examples below
describe registry use after publication. Before publication, pin all required
DOM-family crates to one reviewed release commit as described in
[the consumer guide](../../docs/CONSOLIDATION.md#how-consumers-depend-on-the-crates).

## Where it sits

```
turbo-dom ──► turbo-dom-layout ──► turbo-dom-raster ──► turbo-surf (screenshots)
                    ├──► turbo-html2pdf (templating, pagination, PDF emit)
                    └──► turbo-surf (live CSSOM-View: getBoundingClientRect, elementFromPoint, …)
```

Selectors are parsed and matched by turbo-dom's engine (`parse_for_cascade` /
`match_for_cascade` through `style::Navigator`), so layout matches exactly what the DOM APIs
match. Origin: turbo-html2pdf-core 0.3.9's layout half plus turbo-surf's CSSOM-View modules
(turbo-dom 0.6.0 consolidation; [docs/CONSOLIDATION.md](../../docs/CONSOLIDATION.md),
`scripts/verify-copied-layout.sh` for the one-time move).

## Install

```toml
turbo-dom-layout = "0.8"                                            # bundled fonts on
turbo-dom-layout = { version = "0.8", default-features = false }   # caller fonts only
```

MSRV 1.89.

## Features

| feature | default | what it does |
|---|---|---|
| `bundled-fonts` | on | embeds Inter / Roboto, Liberation Serif / PT Serif, Fira Code / IBM Plex Mono (OFL, see `assets/fonts/NOTICE.md`) so documents lay out with zero caller fonts |
| `hyphenation` | on | `hyphens: auto` dictionary hyphenation for `lang=en` / `en-*` (not en-GB): embeds the en-US Knuth-Liang patterns (TeX `hyph-en-us`, ~90 KB, `hyphenation` crate). Off, `hyphens: auto` acts as `manual` |
| `hyphenation-languages` | on | `hyphens: auto` in every other language Chrome 156 on macOS hyphenates (en-GB, ca, cs, da, de, el, es, fi, fr, hr, hu, it, nb / no, nl, pl, pt, ro, ru, sk, sv, uk; `HyphenationLanguage`): embeds all of the `hyphenation` crate's TeX patterns (~3 MB; the crate cannot embed a subset). Implies `hyphenation`; drop it to keep English only |
| `svg` | off | the PDF SVG pipeline: `image::probe` / `image::decode` route `image/svg+xml` through the shared rasterizer at 2x (implies `svg-rasterize`) |
| `svg-rasterize` | off | the shared SVG rasterizer alone (`svg::rasterize`, resvg `=0.45.1`, pinned: 0.46+ changes raster output) without routing `probe`/`decode` through it — what turbo-dom-raster enables |
| `perf` | off | hot-path counters (`perf` module, `hot!` macro) |
| `serde` | off | `serde::Serialize` for the `cssom_view` metrics records (turbo-surf returns them to page script) |
| `test-support` | off | `test_support`: font fixtures read from `assets/fonts` (`FIXTURE_FONTS_DIR`, `font_bytes`, `registry`, …), `style` pairs, test-only tree literals that build a `Tree` (`literal`), `FontFace::collection_fixture_faces`; for this crate's and downstream tests (the integration tests enable it via a self dev-dependency), never in production |

## API

```rust
use turbo_dom_layout::{layout_html, Diagnostics, FontRegistry, Fragment, RenderError};

fn lay_out(html: &str) -> Result<Fragment, RenderError> {
    let fonts = FontRegistry::new(); // bundled OFL faces (default `bundled-fonts`)
    let mut diags = Diagnostics::default();
    layout_html(html, "", 600.0, &fonts, &mut diags) // extra CSS, 600 px content width
}
```

- **HTML entries** (`html_layout`): `layout_html`, `layout_html_with_images`,
  `layout_html_tree`, `layout_html_tree_in_viewport`, `layout_boxes` / `layout_boxes_tree`
  (border boxes like `getBoundingClientRect()`), `parse_html_tree`, `style_html_tree`,
  `collect_style_css_tree`, `HtmlOptions`. They style the whole document as Chrome does:
  head `<style>`s, real `<html>`/`<body>` boxes, `body { margin: 8px }`, root-relative
  `rem`, and the canvas background.
- **Cascade** (`style`): `TreeView` (html2pdf mode, which can carry opaque `MarkerKind`
  markers from a `MarkerClassifier`), `Roots::{Detached, Document}`, `style_input` /
  `StyleInput`, `Cascade` (`for_document`, `with_fullscreen`), `build_cascade`,
  `ComputedStyle`, `StyleOptions`, `user_agent_css` / `fullscreen_user_agent_css`, and the
  root font helpers (`root_font_px`, `document_root_font_px`, `root_font_scope`).
- **Layout** (`layout`): `layout`, `layout_with_options`, `layout_with_images`,
  `layout_in_viewport`, `layout_recorded` / `layout_recorded_in_viewport` (`LaidOut` +
  `NodeSources`: box → source node, for PDF/UA tagging and links). Options are in
  `LayoutOptions` (`flatten_inline_elements: true` keeps the pre-0.7 flattened inline
  model on the PDF path; off, inline elements are inline boxes like Chrome). The galley types are `Fragment`, `FragmentContent`, `ImagePlacement`,
  `ClipRect`, `BoxShadow`, `LinearGradient`, `Transform2D` and `BreakMeta`.
  `display: list-item` boxes get their `::marker` as Chrome 156 generates it: `list-item`
  counters (`<ol start reversed>`, `<li value>`, the `type` attribute), the `list-style-type`
  counter styles / strings / `disc` `circle` `square` shapes, and `list-style-position`
  (an outside marker beside the first line box). A marker is sourceless: in the galley it
  is a `Box` / `TextLine` fragment under its list item (`NodeSources::list_markers` maps it
  to the item's box; html2pdf tags it `Lbl`), in a snapshot `LayoutSnapshot::list_marker_owner` names its item, which it hits.
- **Writing modes and bidi.** `vertical-rl` / `vertical-lr` lay out through a logical
  layer (block, inline, flex, grid, table, floats, absolute boxes, orthogonal items, upright
  text, the central baseline, form controls; `TextLine::vertical` / `upright`; nothing
  raises `SnapshotError::UnsupportedVerticalWriting` since turbo-dom#239).
  Inline layout is UAX #9 bidi (`layout::inline::bidi`) with Blink's caret adjustment; RTL
  boxes and viewports scroll from the right (`ScrollMetrics::min_x`).
- **Painting inputs.** `BorderRadii` (per-corner elliptical radii, `as_uniform()` for a
  single-radius consumer), `Fragment::overflow_clip`, background layers with
  size / position / repeat / origin / clip (`ClipRect::radii`), inline-box fragments with
  `box-decoration-break` (backgrounds in vertical spaces resolve against the physical box),
  `TilePattern` (one repeating-pattern fragment per background layer) and `GradientSpec`
  (length / double-position / repeating stops). Form controls get Chrome 156's native
  appearance as ordinary galley boxes (`appearance: none` opts out), and `<input
  type=image>` is a replaced image control.
- **Containment.** `container-type` and `contain` (`size` / `inline-size` / `layout` /
  `content` / `strict`) size contained axes as if empty and establish an independent
  formatting context.
- **Text** (`text`): `FontRegistry` (`new`, `FontRegistry::system(SystemFontPolicy)` for the
  process-wide installed fonts), `FontFace`, `layout_text`, `TextStyle`, `LineBox`, `Align`,
  `WhiteSpace`. `FontFace::from_web_font_bytes` loads an `@font-face` face like Chrome
  (ignoring the legacy `kern` tables Chrome ignores, with Chrome's web-font vertical
  metrics, and shadowing installed faces of its family in a `FontRegistry`;
  `FontFace::is_web_font`); `FontFace::canvas_text_metrics[_with]`
  is canvas `measureText`; text advances are Blink's 1/64px LayoutUnit advances
  (`blink_advances`). `cmap` provides the reverse cmap for text extraction.
- **Images** (`image`): `ImageResolver` / `NoImages`, `probe` (header size and EXIF
  orientation for PNG / JPEG / GIF / WebP / BMP / ICO / AVIF / JPEG XL, and SVG under
  `svg`), `probe_natural` (`naturalWidth/Height`), `PngFrame` (the one PNG decode),
  `decode_data_url`. Truncated bodies follow Blink's load decision. `Intrinsic` carries
  `natural_ratio: Option<f32>` (a `Some(width / height)` for an image with a natural
  aspect ratio and no natural size, else `None`), built by
  `Intrinsic::ratio_only(width, height, ratio, has_alpha)`; layout then sizes an auto
  box from the ratio and the containing block like Chrome 156 (turbo-dom#320).
  `Intrinsic` is non-exhaustive in practice: construct it with `Intrinsic::new(..)` or
  `..Intrinsic::new(..)` rather than a struct literal.
- **SVG** (`svg`, under `svg-rasterize`): `svg::rasterize(bytes, scale, Oversize)` and
  `natural_size` / `natural_sizing(bytes) -> Option<((f32, f32), Option<f32>)>` (the
  natural size plus `Some(ratio)` for a viewBox-only SVG, else `None`).
- **Canvas content** (`canvas_image_name(handle) -> String`,
  `canvas_bitmap_size(width, height) -> (u32, u32)`): the opaque image name under
  which the embedder's `ImageResolver` serves a `<canvas>` element's rendered bitmap
  (turbo-dom-raster's `CanvasContents`), and the canvas's natural bitmap size (its
  `width` / `height` attributes, 300 x 150 by default, clamped to Chrome's maximum
  area).
- **Live IDL state.** `INDETERMINATE_ATTR` is the attribute a live embedder adds to a
  checkbox's `StyledElement` from `live::snapshot`'s `post_cascade` hook when a script
  set its `indeterminate` IDL flag; the cascade then paints Chrome's indeterminate
  dash (turbo-dom#293). Static embedders carry this flag through
  `turbo_dom_raster::IdlStates::indeterminate_inputs`.
- **Hyphenation.** `AutoHyphens` is the compiled `hyphens: auto` state of an element:
  a `language: HyphenationLanguage` field (new `#[non_exhaustive]` enum, built from a
  BCP 47 locale with `HyphenationLanguage::from_locale`) selects the TeX pattern dictionary
  loaded under the `hyphenation-languages` feature. Outside English a capitalized word
  still hyphenates, as in Blink (turbo-dom#289).
- **Live documents** (`live`, "surf mode"): `live::capture` / `live::snapshot` over an
  embedder's composed tree. They take pre-matched rules (`PreMatched`) and inline
  overrides, with fixed budgets; failures are `LiveError`.
  `layout_snapshot::{LayoutSnapshot, snapshot_live_tree, snapshot_html_live_tree_with_text, …}`
  records source provenance; `unsupported_inline_geometry` fails a single element instead
  of the whole snapshot.
- **CSSOM-View** (`cssom_view`): `metrics`, `hit` (`elements_at_point`), `scroll`,
  `visibility` (`checkVisibility`), `inline`, `text` (`caret`), `range` (Range rects), and
  the `Composition` scope graph. The embedder supplies scroll state and effective `zoom`.
- Diagnostics: `Diagnostics`, `RenderError`, `CompileError`, `Lint`. Markup types: `Tag`,
  `Attr`. The crate re-exports `turbo_dom`.

## Gates

- Line coverage CI floor: **99.75** (blocking). The older 99.86% report is historical;
  corrected-tool final coverage remains pending after the confirmed mapper false pass.
  See the [coverage closeout status](../../docs/RELEASE-v0.8.12.md#coverage-closeout-status). Run locally with
  `cargo tarpaulin --config crates/turbo-dom-layout/tarpaulin.toml`.
- CI `layout` job:
  - clippy pedantic `-D warnings`: default, all shipped features, no default features;
  - tests: default, `svg`, `perf`, `serde,test-support`;
  - `--no-default-features` against an exact list of 43 known failures (tests that assume
    the bundled fonts; `scripts/baseline-red/`, turbo-html2pdf#28);
  - wasm32 and musl checks.
- MSRV 1.89 check.
- Pull requests run on Linux; macOS is added in the release run.
- Cyclomatic complexity ≤ 9 has been **blocking** since 0.8.3. It replaces
  the old cc ≤ 5 allow-list.

## Testing

```bash
cargo test -p turbo-dom-layout                       # default (bundled-fonts)
cargo test -p turbo-dom-layout --features svg        # + perf, serde,test-support
python3 scripts/check-baseline-red.py scripts/baseline-red/turbo-dom-layout-no-default-features.tsv -- -p turbo-dom-layout --no-default-features
```

- **Fixture fonts.** Text-geometry tests lay out with
  `test_support::fixture_fonts()` (`assets/fonts`: Liberation Serif / Inter / Fira Code as
  `serif` / `sans-serif` / `monospace`), never with host fonts. Their expected values come
  from Chrome 156 with the same files loaded through `@font-face`
  (`scripts/fixture-font-chrome-controls.mjs`). Only the tests of the host-font policy
  itself (`native_serif_policy`, `native_generic_families`, `original_text_units`) read
  installed fonts, and they are macOS-only.
- **Generic families: bundled vs host.** `FontRegistry::new()` alone resolves the generics
  to the bundled faces (`sans-serif` = Inter: at 16px a 20px `line-height: normal` line
  (ascent 16 + descent 4) and "Hello world" 85.41px wide), not to Chrome's host faces, so
  text laid out without system fonts is taller and wider than Chrome's and can wrap
  earlier (a 120px block). Chrome 156 on macOS uses Helvetica (an 18px line, 79.14px); on
  Linux fontconfig's sans face (Liberation Sans / DejaVu Sans). For Chrome parity load the
  host fonts: under both `SystemFontPolicy::Default` (`load_system_fonts`, PDF / raster)
  and `Html` the macOS `sans-serif` is Helvetica, `serif` Times New Roman (PDF) / Times
  (HTML) and `monospace` Courier New (PDF) / Courier (HTML, #260), checked against Chrome 156 by
  `tests/native_generic_families.rs` (`scripts/native-generic-families-chrome-control.mjs`,
  miaskiewicz/turbo-dom#259).
- **Chrome 156 controls.** Fixtures in `tests/fixtures/*_chrome15x.json` are recorded by the
  repository's `scripts/*-chrome-control.mjs`:
  - `html-document` (document styling and table / block layout);
  - `live-geometry` (live tables, fullscreen);
  - `cssom-view` (scroll / visibility / caret / Range);
  - `image-formats`, `image-orientation`, `image-truncation`;
  - `cascade-selectors`.

  The tests that assert them include `tests/html_document_chrome.rs`,
  `tests/cascade_selectors_chrome.rs`, `tests/image_*_chrome.rs` and
  `src/live/chrome_tests.rs`.
- `test-support` also gives downstream crates these fixtures, `ComputedStyle` pairs and
  tree literals. turbo-html2pdf's tests use it instead of copying `assets/fonts`.

## Links

[turbo-dom](../turbo-dom/README.md) · [turbo-dom-raster](../turbo-dom-raster/README.md) ·
[docs/selector-engine.md](../../docs/selector-engine.md) ·
[docs/CONSOLIDATION-TESTS.md](../../docs/CONSOLIDATION-TESTS.md) ·
[CHANGELOG](../../CHANGELOG.md) (the behaviour fixes, each with its issue and control) ·
[assets/fonts/NOTICE.md](assets/fonts/NOTICE.md)

License: MIT (bundled fonts: OFL 1.1, see NOTICE).

### Owned native layer evidence

`LayoutSnapshot::capture_layer_stack(identity, max_items)` copies a bounded,
versioned back-to-front native paint schedule. IDs join the capture's source
and fragment records; geometry is in document CSS pixels, with an affine matrix
and quad. The capture is immutable and may outlive the snapshot. Its supplied
frame, document, snapshot and revision IDs are caller labels: the layout producer
cannot validate them. IDs scoped to one capture must not be used after navigation
or mutation without host validation. At most 10,000 participants and 64 ancestors
per participant are returned; truncation is explicit. Parent or context IDs can
refer to omitted records.
Detailed native context reasons come from the exact post-box-generation styles
used by the native predicate. They cover fixed/sticky positioning, isolation,
containment, filter, backdrop filter, perspective, clip path, mask image, blend
mode, will-change, supported individual-transform identities, and presented-style
evidence. In-flow native z-index is
reported separately. This describes this engine's context decisions, not a
browser-complete CSS trigger audit. Detailed reasons are unavailable when the
box tree exceeds 10,000 nodes, a node ID is duplicated, or a border-fragment
join is missing, ambiguous or disagrees about positioning.
Each uniquely joined border item also reports the native post-boxgen z-index
style text (or absent, omitted above 128 bytes, or unavailable) and whether its
native box is positioned or belongs to the actual flex/grid formatting parent.
This eligibility is separate from the native applied integer level, and does
not claim authored or browser-computed CSS. Top-layer processing may rewrite
the native box value.
The native box visibility keyword is recorded separately from own and effective
group opacity. A visible child of a hidden ancestor keeps its own visible state.
Missing, ambiguous or non-box provenance reports visibility unavailable; these
values do not establish clipping, occlusion, hit testing or pixel visibility.

The producer does not collect frame trees, HTML/text, root-frame mappings, complete
clip chains, hit tests, top-layer state, or visibility/occlusion proof. These capability gaps
are explicit in the output. Native paint order is evidence of this engine's paint
schedule, not browser pixel parity or a compositor-layer inventory. The optional
`serde` feature enables serialization. A host must capture coherent frames and
validate revisions before constructing cross-frame results.

`large_layer_capture_records_cost_and_enforces_output_bound` records the cost of
copying 128 items from a 1,501-fragment layered snapshot. A local macOS arm64
debug run took 1.76 ms and serialized to 89,071 bytes. Timing excludes layout,
varies by machine, and is not a performance guarantee. The separate 10,000
fragment and 64-level work ceilings apply before building the paint schedule.

`native_descendant_fragment_bounds(fragment_id)` separately unions nonempty
native layout-descendant fragment AABBs in document coordinates. It requires a
complete, well-formed layer capture and reports the number of descendant
fragments. This union does not apply clips or nested scroll and excludes effects
outside fragment bounds; it is not visual coverage or pixel visibility.
`native_descendant_fragment_bounds_batch(max_entries)` computes these unions
for a complete capture in linear work over its bounded fragment tree. Output is
in native paint order, has an explicit entry limit and truncation flag, and
retains the same geometry limits.

### Structural-only source evidence

`capture_layer_structural_sources` reads a borrowed native `Tree` without layout,
script, or guest getters. Supply the physical document number, a
`LayerCaptureIdentity`, the host's current revision, requested `SourceId`s, and
source/unit limits. It returns owned UTF-16 outer HTML for supported connected
HTML elements or the whole raw UTF-16 text-node value. Raw text is not rendered
text; styles and rendered text are explicitly unavailable. Requests are deduped
in input order, with a 1,024-request scan, 256-source, 10,000-node and 65,536-unit
ceiling. Each subtree is capped at 512 nodes and 4,096 units; conservative
preflight may refuse content that would fit after serialization. Detached,
foreign, missing, unsupported or over-budget sources have typed omissions.
Template contents, noscript, foreign namespaces and namespaced attributes remain
unavailable in this serializer path. Identity/revision labels are host-supplied;
the host must validate document ownership and capture currency independently.
The optional `serde` feature serializes this structural-only result.

### Coordinating host frame evidence

`layout_snapshot::coordinate_frame_layers` joins bounded `FrameLayerRecord` values
from a trusted host for one capture ID. `RootWithFrames` includes the full supplied
tree. `Frame { frame_id, include_descendants }` returns that frame, optionally its
children, plus ancestor metadata without ancestor content. Inaccessible frames
must be supplied as `FrameLayerContent::Unavailable` with a reason; absence does
not mean an empty or visible document.

The coordinator checks snapshot, frame, document and revision labels for internal
agreement, rejects duplicate IDs and malformed frame trees, and orders siblings by
frame ID. Labels are supplied by the host: this does not verify live freshness,
access policy, source ownership, or a coherent capture epoch. The host must do
those checks. Complete nonempty captures must have one matching layout and paint
root. Truncated captures may omit roots; conflicting visible roots are rejected.
Geometry stays in each document's local coordinates; embedding transforms, frame
clips, scrolling and root coordinate mapping are unavailable.
The output owns its records and is serializable with the `serde` feature.

A native embedder can implement `FrameLayerHost` and call
`capture_host_frame_layers(&mut host, snapshot_id, scope, max_items_per_frame)`.
The adapter validates the enumerated tree before requesting native captures,
captures only the selected scope in parent-first order, keeps explicit blocked
frames, and fails if the host's epoch changes. The host must provide a monotonic
epoch covering every relevant frame, document, style, layout and scroll change;
otherwise matching epoch values do not prove consistency. The callback must use
trusted native state and avoid guest script. The returned host epoch is a record
of this check, not a guarantee of freshness after return.

`HostFrameLayerSnapshot::project_document_quad_to_root` composes host-supplied
child-document-to-parent-document affine matrices after checking capture, epoch,
document, revision and embedding IDs. The host supplies border, transform and
scroll effects in those matrices. This is projection of the supplied inputs; the
adapter cannot independently verify them. It does not apply clips or prove
visibility, and it does not produce root-viewport coordinates.

`HostFrameLayerSnapshot::intersect_native_quad_with_frame_viewports` clips one
captured native layout quad against a host-supplied effective viewport for every
frame on its path to the root. Snapshot, epoch, document, revision, embedding
and transform labels must match; the host must attest effective scroll, border
offsets, topology and live freshness. The returned polygon uses floating point
root-document coordinates. Edge-only and zero-area intersections are empty, and
rounding can differ from a browser. CSS and overflow clips, masks, effects,
occlusion and raster pixels are not represented. Incomplete layer captures and
ill-conditioned transforms are refused.

Layer output limits do not bound construction of the underlying layout snapshot.
Before building an additional paint schedule, layer capture rejects snapshots
with more than 10,000 native fragments or depth above 64 and sets
`work_budget_exceeded`; it returns no items in that case. `max_items` limits
copied output within that separate work ceiling.

When native box provenance is available, `native_top_layer` identifies the
boxgen-emitted owner or anonymous backdrop, its owner layout node, pair ordinal,
and optional host rank. `host_ranks_applied` says whether all emitted ranks were
present and unique and used for boxgen sorting. This is native boxgen order,
not proof of paint order, browser membership, current host state, or complete
top-layer capture. Missing or ambiguous box provenance leaves it unavailable.

Layer items expose native `self_clip` and `descendant_overflow_clip` rounded
rectangles when those clips exist. Rectangles are relative to the fragment's
untransformed border-box origin; radius pairs follow top-left, top-right,
bottom-right, bottom-left order. Overflow clips affect descendants, while self
clips affect the box and subtree. These shapes are native paint inputs, not a
complete clip chain or proof of clipped pixels; the capability remains marked
unavailable for full clip geometry and visibility.

`LayoutSnapshot::capture_layer_paint_content(identity, max_items, max_units,
max_glyphs)` produces one layer stack and owned content records joined by actual
fragment IDs. Text records retain the native shaped UTF-8 string and positioned
glyphs with shaped-byte ranges; text-enabled snapshots additionally provide actual
original-source UTF-16 ranges, whitespace-collapse, advance and bidi metadata.
`glyph_text` uses those actual glyph clusters in native order, omitting only
CSS-collapsed whitespace whose captured advance is zero. The shaped input stays
unchanged, including its collapsed source characters. Without source provenance,
`glyph_text` is unavailable; no string-only whitespace normalization is applied.
Source ranges on anonymous generated runs do not acquire a DOM source identity;
join the layer's source ID before treating ranges as DOM text offsets. Native font
size, color and orientation come from the same paint fragments. Glyph IDs are
native face-local evidence; font bytes and a replay certificate are not exported.
A deduplicated source-text table distinguishes native source input from original UTF-16 supplied
to capture, preserving those original units when present. Generated `::marker`
fragments retain their proven list-item owner; anonymous fragments acquire no
invented DOM or `::before`/`::after` identity. Solid box background colors are
included separately from text paint.

The shared source/shaped/glyph-text budget is at most 65,536 UTF-16 units, with at most
65,536 glyphs and the existing 10,000 layer-item bound. Text fragments are atomic:
insufficient space returns a typed omission rather than partial glyph clusters.
Missing source metadata, other paint kinds and unavailable text geometry remain
explicit. The result owns its data and survives the layout snapshot. Shaped text
is per native fragment in paint order, not DOM `innerText`, logical reading order,
complete computed CSS, visible text, or a browser text-layout parity claim. The
pinned Chrome 158 control covers ASCII case transformation, whitespace collapse,
font size, color and exclusion of `display:none` text; glyph metrics and complete
Unicode/bidi text behavior remain separate.

`LayerStackSnapshot::native_rect_clip_chain(fragment_id)` returns native
rounded-rectangle clip inputs in paint application order, including clip-only
ancestors replayed for promoted items. It requires a complete native schedule
and rejects malformed references and over-budget chains. Entry matrices are
layout transforms; native raster placement can differ at fractional origins.
For HTML boxes with trusted namespace provenance, simple rectangular
`clip-path: inset(...)`, `rect(...)`, and `xywh(...)` values feed the native clip,
including elliptical and percentage `round` radii. Supported `circle(...)` and `ellipse(...)` forms accept
absolute or percentage radii, side keywords, and two-coordinate centers; lengths
above 1,000,000 CSS pixels are unsupported. A rounded shape combined with legacy
`clip`, reference-box variants, and other shapes remain unsupported. Supported
calculated lengths follow the native length parser's subset.
Static raster screenshots also accept axis-aligned elliptical quarter, half,
and three-quarter arcs in a `path()` clip, including 90-degree rotations within
±360 degrees. Their integer radii must be at most 64px, endpoints must be integer
coordinates within 512px, and the complete path is limited to 256 points.
Non-cardinal endpoints also require their normalized squared distance to lie in
[0.01, 0.99]; near-coincident or near-diameter endpoints remain unavailable. This is a bounded chord approximation with less
than 1/128px geometric error under the admitted transform and scale limits;
antialiased edge pixels can differ. The capture rejects transforms, zoom,
scale above 1, and unsupported origins. SVG, retained scenes, optimized region
paint and arc hit testing remain unavailable for this path.
Complete CSS clip paths, frame clips, native raster
placement and pixel visibility remain unavailable. Callers must use unmodified
producer output.

`LayoutSnapshot::native_layer_hit_observation` can record a bounded native
front-to-back hit list for a deliberately narrow single-frame HTML light-DOM
capture. It checks the complete layer capture, native tree, exact captured source
styles and parent joins. The host must validate the physical document/revision
and certify zero root/nested scroll. Bounded native text nodes must match the
snapshot's original UTF-16 and parent identity; generated or ambiguous text
fragments are refused. HTML, empty head, body, block div and uniquely mapped
single-fragment inline span participants are admitted; split inline spans are
unavailable. Shadow trees, frames, inert/top-layer participants,
transforms, clips, filters, rounded borders and other unsupported states are
refused. The first native hit is retained even when the hit-list limit
is zero. This is native hit evidence, not browser parity, retargeting or an
interactability guarantee. `native_layer_hit_observation_with_scroll` additionally
accepts a host-attested complete, current and clamped per-element map plus a
separate standards-mode HTML viewport offset. The admitted profile is horizontal
LTR with symmetric `overflow:hidden` scrollers, no fixed/sticky boxes or stable
scrollbar gutters. Offsets must be nonnegative 1/64px multiples whose total is at
most 131,072px per axis. Missing, stale, unsupported or unproved states fail
closed; host labels do not independently prove scroll freshness or clamping.

`LayerStackSnapshot::native_rect_clip_aabb_observation` compares one native
fragment AABB with the transformed AABBs of its validated native rectangle clip
chain. It requires the host to certify matching identity and zero root/nested
scroll. Empty targets and clips are distinct; singular transforms fail closed.
This is layout-space AABB evidence only. Rounded corners, CSS/vector and frame
clips, raster snapping, effects and pixel visibility are not established;
intersecting every AABB does not prove that any pixels survive.

`LayoutSnapshot::native_scrolled_rect_clip_point_observations` joins a complete
layer capture, physical tree, private native style provenance and host-supplied
effective scroll map before classifying up to 256 viewport points. It reuses the
existing guarded scroll admission and native per-source scroll projection; each
clip moves with its owner ancestors, while that owner's own content scroll moves
the target rather than its clip. The result retains original document-space
geometry and separate translations, plus all supplied effective offsets. It does
not rewrite captured layer matrices or relabel projected geometry as unscrolled.

This path admits standards-mode horizontal LTR light DOM, symmetric
`overflow:hidden` scrollers, 1/64px offsets and at most 131,072px total per axis.
Rounded corners, transforms, fixed/sticky positions, vector effects and frames
remain outside this guarded scroll profile. The host must attest complete,
clamped, current offsets for the exact revision; label equality and numeric
validation cannot prove freshness or clamping. The viewport-owned HTML scroll is
carried once as viewport scroll; effective HTML/body element offsets remain zero.
No hit result is used to infer clip geometry, visibility, pixel coverage or
occlusion. Three fresh Chrome 158 controls retain all raw element/viewport scroll
reads and compare 13 samples plus projected target rectangles. Fractional scroll
requests use Chrome's measured effective values (11 and 16 at DPR 1), and an
out-of-range request verifies the actual clamped owner offset of 140.

`LayoutSnapshot::native_scrolled_rounded_clip_point_observations` extends the
same geometric scroll query to resolved native elliptical corners. Full
source/style/tree and effective-offset admission is shared with the existing
capture checks; only this analytic clip query admits nonzero native radii. The
public native-hit and rectangular-query guards remain unchanged and continue to
reject rounded scenes. This path does not generate a native hit result as proof.
It retains the original clip chain and separate per-owner translations, and uses
analytic corner containment on the translated point.

The supported scroll profile otherwise remains horizontal LTR, standards-mode,
symmetric overflow-hidden owners, no transforms/fixed/sticky/vector/frame effects,
with the same numeric bounds and host freshness/clamping responsibility. Three
fresh Chrome 158 controls compare 18 interior points and projected target
rectangles under nested rounded owners, root+owner scroll and a measured clamp.
Complete CSS/frame clipping, raster edge placement, pixel coverage, visibility and
occlusion remain unavailable; these are sampled native shape observations.

`LayoutSnapshot::native_scrolled_affine_clip_point_observations` additionally
admits canonical 2D `matrix(a,b,c,d,e,f)` transforms for this geometric query.
Each declaration must contain exactly six finite CSS number tokens; linear
components have magnitude at most 16, translation components at most 131,072,
and determinant magnitude at least 1/4,096. Geometry still comes from the actual
captured world matrices; declarations are not used to reconstruct clip bounds.
Native per-owner scroll vectors preserve rotation, shear, reflection and scale,
including negative projected translation under a reflected ancestor. Root scroll
remains a separate viewport translation. Original geometry and clip ownership
are retained unchanged in the result.

Other transform functions/lists, individual transforms, perspective/3D,
fixed/sticky and vector/frame effects remain unsupported. Existing hit,
rectangular and rounded-scroll guards stay strict. The same source/style/tree
provenance checks, complete effective-offset map and host freshness/clamping
responsibility apply. Three fresh Chrome 158 controls compare 21 interior sample
points and target AABBs (within 1/64 CSS px) under rotated rounded overflow,
nested shear/reflection and root+scaled-owner scroll. These are native geometric
samples; raster placement, coverage, visibility, full CSS clipping and occlusion
remain unproved.

`LayoutSnapshot::native_linear_vector_clip_point_observations` consumes opt-in
native paint metadata from the same immutable snapshot (`live::snapshot_with_paint`
or `snapshot_html_styled_tree_with_paint`). Its private sidecars bind
resolved polygon/path contours to a unique native source and reference box; a
rectangular clip bound is never substituted for a missing vector sidecar. Actual
rounded-rectangle inputs remain in the chain, with resolved linear contours,
source ownership and fill rule returned separately. Concave polygons, compound
closed linear paths and evenodd/nonzero winding are supported. Curves, arc
approximations, unknown effects and unavailable reference-box proof reject.

This path requires host-attested zero root/nested scroll. It retains at most
4,096 vector vertices, 256 contours and 256 sample points, with the existing
10,000-fragment/4,096-source bounds and a 65,536-byte unsupported-effect budget.
A point on a linear input edge is `on_vector_edge`, explicitly unresolved rather
than counted inside. No positive coverage, visibility, hit or occlusion claim is
made; complete browser CSS/frame clipping remains unavailable. Four fresh Chrome
158 controls compare all 24 interior samples for a reflected concave polygon,
evenodd compound hole, same-direction nonzero fill and reversed nonzero hole.
Positive rectangles whose projected axes collapse at the model's floating-point
precision fail closed rather than inventing point containment.

`LayoutSnapshot::native_scrolled_linear_vector_clip_point_observations` projects
those private linear vector inputs with complete guarded effective scroll evidence.
Static sidecar preparation is separate from observation: this path never calls a
zero-scroll API with an invented assertion. Every original contour, reference
origin and matrix is retained; viewport points are translated separately for the
target and each actual clip owner. Results label viewport coordinates explicitly
and retain complete supplied offsets and per-owner translations.

This separate profile admits native polygon/path sidecars and bounded canonical
2D matrices after the same private source/style/tree checks. Existing hit,
rectangular, rounded and affine query guards continue to reject vector scenes.
The same resource bounds and host freshness/clamping responsibility apply;
curves/arcs, arbitrary transform lists/3D, fixed/sticky, frames and pixel
coverage/visibility/occlusion remain unsupported. Three fresh Chrome 158 controls
compare 23 interior points and target AABBs within 1/64 CSS px under nested
compound-hole clips, root+clamped-owner scroll and an affine concave clip. Linear
edge samples remain explicitly unresolved after projection.

`LayoutSnapshot::native_cubic_vector_clip_point_observations` consumes actual
same-snapshot cubic path controls and closed contour fill rules. Winding uses the
original cubic geometry. Fixed-depth subdivision only builds enclosing control
boxes for a conservative uncertainty guard; curves are not replaced with line
segments. A point within an expanded subcurve box or within 2 owner-local CSS px
of a straight segment is `near_vector_edge`, never counted inside. The batch
retains original knots/controls, the local guard (2px), subdivision depth (4),
actual segment count and source/reference ownership.

This path admits at most 64 retained path vertices/segments, 16 contours and 256
points with host-attested zero root/nested scroll. It requires private native paint
metadata, rejects approximate arcs and unavailable effects, and preserves the
linear-query refusal of curved scenes. Three fresh Chrome 158 controls compare
19 interior samples and target AABBs within 1/64 CSS px for a reflected cubic lobe,
an evenodd cubic hole and same-winding nonzero overlap. Scrolled curves, SVG arcs,
complete CSS/frame clipping, raster edges, pixel coverage, visibility, occlusion
and independent live-host authority remain unsupported.

`LayoutSnapshot::native_scrolled_cubic_vector_clip_point_observations` adds
complete guarded effective scroll evidence to those same private cubic inputs.
Static preparation and observation are separate; no zero-scroll query is called
with a false assertion. Original controls/contours/matrices and separate native
owner translations are retained, with viewport coordinates labelled explicitly.
The same 64-vertex/segment, 16-contour, 256-point and conservative local edge
uncertainty bounds apply. Existing hit and linear query guards remain strict.

Three fresh Chrome 158 controls compare 22 interior samples and target AABBs
within 1/64 CSS px for nested cubic holes, root+clamped-owner scroll and an affine
cubic owner. Near-edge samples remain unresolved after owner-space projection.
Arcs, general transform lists/3D, fixed/sticky, complete CSS/frame clipping,
raster edges, pixel coverage/visibility/occlusion and independent live-host
freshness/clamping authority remain unsupported.

`LayerStackSnapshot::native_rounded_clip_point_observations` classifies up to
256 document-space points against the actual affine target rectangle and captured
rounded-rectangle clip chain. It maps each point through the inverse owner
transform and tests each elliptical corner analytically; no AABB or tessellated
corner approximation is used. Rotations, reflections, asymmetric radii, nested
clips and promoted paint participants retain the captured clip ownership/order.
The owned result includes target geometry, the original chain and the first
excluding clip index for each sample. Inputs must use matching host-attested
zero-scroll identity; singular/nonfinite geometry, excessive points and overlapping
unresolved radii fail explicitly. A corner with one zero radius is square.

Containment uses closed geometric boundaries; zero-area rectangles are empty.
Boundary antialiasing and raster/hit-test edge conventions are not established.
The chain still marks complete CSS/vector/frame clips and pixel visibility
unavailable. This is native shape evidence, not visibility, hit eligibility,
coverage or occlusion. Pinned Chrome 158 controls compare 25 interior samples
across rotated elliptical overflow, reflected asymmetric corners, nested overflow
with a promoted target, and a CSS ellipse represented by a native rounded clip.
They do not establish arbitrary path or complete browser clipping parity.

`LayerStackSnapshot::native_rect_clip_region` intersects the actual affine target
rectangle with every captured flat rectangular native clip. It returns an owned
document-space convex polygon and its geometric area, rather than intersecting
independent bounding boxes. Reflections and rotated edges are preserved; edge-only
contact has zero area and returns an empty polygon. The complete native schedule
and matching host-attested zero-scroll revision are required. Rounded clips,
singular or invalid geometry, and excessive polygon complexity fail explicitly.
This intersects captured rectangle inputs only: it does not certify complete CSS,
vector or frame clip chains, painted coverage, visibility, hits, or occlusion.
The Chrome 158 control checks interior points across a rotated overflow edge;
it is not a full pixel-coverage control.
Recreate that control with the reviewed `scripts/agent/record-chrome-control.sh
layer-clip-region OUT.json` wrapper, `CHROME_EXECUTABLE` pointing to the pinned
Chrome 158 binary and `PLAYWRIGHT_CORE` to the local Playwright package. The fixture
records binary and collector hashes, viewport, DPR, original HTML and raw hits.

`LayerStackSnapshot::native_viewport_aabb_observations` compares captured native
document-space AABBs with the local frame viewport. The host must supply matching
identity and certify zero root and nested scroll for that revision; nonzero or
unproved scroll is unavailable. Edge-only contact is outside, and empty boxes
are distinct. This bounded observation uses AABBs for transformed boxes; it
excludes frame and CSS clips, effects, occlusion, raster rounding and pixel
visibility. Capture truncation and the 1,024-item output limit are reported
separately.

`LayerStackSnapshot::box_overlap_candidates(fragment_id, max_candidates)` lists
later captured native paint items whose transformed fragment bounds overlap the
target's bounds. It scans at most 10,000 captured items and returns at most 512
candidates in paint order. Bounds are axis-aligned; clips, shadows, outlines and
other out-of-box paint are not applied. The result explicitly records capture and
candidate truncation and never claims actual pixel occlusion or complete coverage.
