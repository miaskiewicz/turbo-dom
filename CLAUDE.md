# CLAUDE.md

Dev guide for this repo. See [the crate map](docs/CONSOLIDATION.md) for the current architecture and `README.md` for usage. The original npm design is preserved in the [historical archive](docs/RETIRED-NOTES.md).

## What this is

The shared browser-engine base of turbo-test, turbo-html2pdf and turbo-surf (v0.8.10):

- the npm package `@miaskiewicz/turbo-dom` — a lazy JS DOM runtime (`src/runtime/`) over a
  native html5ever parser (`turbo-dom-parser`: napi-rs addon + wasm-bindgen fallback over one
  shared `src/core.rs`; `parse` returns a nested tree, `parseBuffer` the SoA typed-array buffer
  the runtime inflates from);
- the native DOM-family crates: `turbo-dom` (Rust DOM, selector engine, CSSOM), `turbo-dom-layout`,
  `turbo-dom-raster`, `turbo-dom-browser-env` (rtdom <-> V8) and the independently versioned `turbo-dom-v8` (generated
  rusty_v8 fork), `turbo-dom-tiny-skia` and `turbo-dom-rav1d` dependencies. Crate map and dependency graph: `docs/CONSOLIDATION.md`.

## Build & test

### Chrome 158 oracle is LOCAL — never say otherwise

Chrome 158.0.8127.88 is checked in under `.evidence/` and available to every
Rust-side test and Chrome-control script:

- Binary: `/Users/grzegorz/github-flux/turbo-dom/.evidence/release-0.8.12/chrome158/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing`
- Pinned SHA-256: `61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97` (matches `scripts/agent/chrome-oracle-pin.json`)
- `.evidence/` is gitignored, so a fresh clone or a worktree other than
  `/Users/grzegorz/github-flux/turbo-dom` will NOT contain it — reference the
  absolute path above from any worktree.
- `PLAYWRIGHT_CORE` path: `/Users/grzegorz/github-flux/payroll-app/node_modules/playwright-core`
- Wrapper: `scripts/agent/record-chrome-control.sh` verifies probe hash,
  Chrome version and Biome formatting before running. Register each new probe
  in `scripts/agent/chrome-oracle-probes.json` first.

Capture command template (replace `<probe>` and `<out.json>`):

```bash
CHROME_EXECUTABLE="/Users/grzegorz/github-flux/turbo-dom/.evidence/release-0.8.12/chrome158/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing" \
  PLAYWRIGHT_CORE=/Users/grzegorz/github-flux/payroll-app/node_modules/playwright-core \
  scripts/agent/record-chrome-control.sh <probe-short-name> <out.json>
```

Do NOT skip fixture capture with "no Chrome locally". If the binary is missing
(path above returns nothing), run `python3 scripts/prepare-generated.py --download`
or ask the parent; do NOT ship a synthetic / hand-crafted fixture.

### Build & test commands

```bash
python3 scripts/prepare-generated.py --download # before clean direct Cargo commands; source only, no SDK selection
npm run build         # native addon → turbo-dom-parser.<platform>.node + index.js/.d.ts (napi codegen)
npm run build:wasm    # wasm32 fallback
npm test              # JS: node --test  (MUST glob: 'test/*.mjs' — `node --test test/` is misparsed on Node 24)
npm run test:cov      # same suite + coverage gate (runtime lines 100 / funcs 100 / branches≥97.3)
npm run test:rust     # cargo test -p turbo-dom  (rtdom crate tests + conformance)
npm run conformance   # html5lib-tests gate (parser, JS serializer)
# --- Rust-native DOM runtime (rtdom) ---
npm run build:rtdom        # cargo build -p turbo-dom --release
npm run conformance:rtdom  # html5lib-tests gate run THROUGH the rtdom tree (direct, 100%)
npm run profile:churn      # build the CPU-profiling example + print the macOS `sample` hint
# --- lint + perf gates (CI-enforced) ---
cargo clippy -p turbo-dom -p turbo-dom-parser -p turbo-dom-layout -p turbo-dom-raster --all-targets -- -D warnings   # clippy::pedantic-clean via [workspace.lints] (CI base/layout/raster jobs; --workspace would also build browser-env + V8, which the v8 job covers)
cargo test -p turbo-dom-layout                           # layout engine (+ --features svg / perf)
cargo test -p turbo-dom-raster                           # screenshot painter
scripts/verify-copied-layout.sh                          # S1 moved code (at VERIFY_REF) == its source commits (+ allow-listed rewrites)
cargo test -p turbo-dom churn_alloc_gate -- --ignored    # perf gate: churn allocs/op ≤ 380 (≈363)
cargo test -p turbo-dom --test cascade_selectors_chrome  # selector engine vs the Chrome 156 control
cargo test -p turbo-dom-layout --test cascade_selectors_chrome  # the same control end to end (HTML-path cascade)
scripts/check-no-selector-dual.sh                        # the retired selector-dual gate must not come back
python3 scripts/check-baseline-red.py scripts/baseline-red/turbo-dom-layout-no-default-features.tsv -- -p turbo-dom-layout --no-default-features
python3 scripts/check-versions.py                        # one release version in every manifest (CI guard; --tag in publish)
python3 -m unittest discover -s scripts -p 'test_*.py'   # release helper (publish-crates.py) self-tests
python3 -m unittest discover -s tools/parity -p 'test_*.py'  # parity harness self-test
npm run complexity:rust   # cc-check --max 9 over tracked Rust except browser-env (needs cc-check on PATH, below)
npm run complexity:js     # oxlint `complexity` max 9 over src/ (.oxlintrc.complexity.json)
```

CI (`.github/workflows/ci.yml`) has one job family per crate (base / layout / raster / v8 +
browser-env matrix / msrv 1.89 (base/layout/raster) / guards / coverage floors / complexity).
PR events run on Linux + Windows; branch pushes alone have no CI push trigger.
Manual dispatch with `darwin=true` adds macOS arm64 without publishing.
`publish.yml` calls the same matrix with `darwin: true` on an authorized `v*` tag,
then publishes packages in dependency order. The separate mutation-sweep workflow
is not part of a green ordinary CI result. Linux binaries (napi
matrix, publish `crates`) build on `ubuntu-22.04`(`-arm`), glibc 2.35, never `ubuntu-latest`;
the npm job ships the napi matrix's `.node` artifacts (it builds only the WASM targets, never
`prepublishOnly`). `scripts/check-glibc-ceiling.sh` fails any linux-gnu `.node` needing > GLIBC_2.35,
and also fails on a missing file, a readelf failure or no GLIBC_ symbols (it uses `readelf -W --dyn-syms -V`, which reads the arm64
addon on an x64 runner; `objdump -T` cannot) (self-test
`scripts/test_check_glibc_ceiling.py`); callers name the expected files, never a bare glob. A newer
push to a PR cancels its superseded run (`concurrency`: one group per PR); every other run (main,
tag, publish's workflow_call) gets its own `run_id` group, so it is never cancelled or dropped
as pending. See `docs/CONSOLIDATION.md`.

**Two independent runtimes, one repo.** The JS runtime (`src/runtime/*.mjs`, the npm/vitest path)
and the Rust runtime (`crates/turbo-dom`, the workspace-member crate published to crates.io as
`turbo-dom`) never touch each other. The Rust DOM engine lives in **one place** — that published
crate — so there's no duplicated copy to keep in sync (the root parser crate has no rtdom module).
rtdom's line coverage is gated in CI at 100%
(`cargo tarpaulin --engine llvm -p turbo-dom --include-files 'crates/turbo-dom/src/*'`); the
other floors are turbo-dom-layout 99.75, turbo-dom-raster 100 (default / avif / jxl) and
turbo-dom-browser-env 97.6 (`ci.yml` `coverage` matrix; blocking). The root parser package's `src/core.rs` is
gated at 100% too (`--include-files src/core.rs`; `src/core/conformance_tests.rs` runs html5lib-tests
and the Chrome 156 control through the `Node` and `Soa` outputs) — its `src/lib.rs` / `src/spike.rs`
napi / wasm glue only runs in Node / a wasm host, so the JS suite covers it. Every line is covered by a test
that asserts behaviour (web-observable behaviour against a Chrome 156 control); a provably dead
defensive line is removed or `unreachable!()` with its proof in a comment — never a no-op test
or a coverage exclusion. Its
`bench`/`dump`/`conformance`/`gauntlet` modules are `#[cfg(test)]` gate harness, not shipped
(tarpaulin skips them). The
crate publishes from `publish.yml` on a `v*` tag (after turbo-dom-v8, before turbo-dom-layout).

**`crates/turbo-dom-v8` is generated, not vendored.** The current graph
uses the Chrome 158 / V8 15.8.62.31 fork, maintained as `pins-158.json`, licensed
inputs, reviewed patches and `scripts/generate_158.py`. Generated crate source goes
under the gitignored `crates/turbo-dom-v8/crate/`; native execution requires its
matching hash-verified SDK and bindings. Clean base Cargo resolution needs the
generated manifest, but does not build or select a native SDK. Historical 150
inputs remain separately reproducible. See
[crates/turbo-dom-v8/README.md](crates/turbo-dom-v8/README.md) for the contract.
Generator tests: `python3 -m unittest discover -s crates/turbo-dom-v8/scripts -p 'test_*.py'`.

**`crates/turbo-dom-rav1d` is generated the same way.** It is rav1d 1.1.0, plus upstream's
memorysafety/rav1d#1497 fix, with every `extern "C"` turned into `extern "C-unwind"`, so
turbo-dom-raster's AVIF decode can catch a decoder panic (turbo-dom#535). It is built from
the pinned crate by `scripts/generate.py` into the gitignored `crate/` and published to
crates.io as `turbo-dom-rav1d`. turbo-dom-raster depends on the published version. See its
README. Generator tests: `python3 -m unittest discover -s crates/turbo-dom-rav1d/scripts -p 'test_*.py'`.

Toolchain: Node ≥ 24, Rust 1.98.0 via rustup (CI's pin; MSRV 1.89 for turbo-dom/-layout/-raster, 1.91
for -v8/-browser-env; `source $HOME/.cargo/env` if cargo isn't on PATH).

**Pre-commit hook** (`.githooks/pre-commit`, zero-dep — wired via the `prepare` script setting
`core.hooksPath=.githooks` on `npm install`): runs `npm run test:cov` when `src/`/`test/` is
staged, so every commit gates tests + coverage + conformance (conformance.test.mjs runs in the
suite). Never bypass it with `git commit --no-verify`. Coverage-ignore a truly-unreachable defensive line
with `/* node:coverage ignore next */` (sparingly) — prefer restructuring or a test.

**Lint + perf gates (CI-enforced, not pre-commit).** The parser and the turbo-dom / -layout /
-raster crates enable `clippy::pedantic` (the root package via its own `[lints.clippy]`, the
crates via `[lints] workspace = true` → the root's `[workspace.lints.clippy]`), with a documented allow-list for the lints that don't fit a
DOM/parse/layout engine (the f64↔int cast family, `float_cmp` on canonical values, single-char
tokenizer vars, missing-panics/errors-doc, …). CI runs `cargo clippy -p turbo-dom -p turbo-dom-parser
--all-targets -- -D warnings` plus the root crate's `wasm-bind`/`wasm-runtime` variants, so any pedantic
warning fails (the layout, raster and browser-env jobs lint their crates the same way, at default lints). A deterministic perf gate, `rtdom::bench::churn_alloc_gate`, asserts the mutation-churn path
stays ≤ 380 allocs/op (measured 363 — the count is load- and opt-level-independent, so it's stable
on CI where wall-clock would flake). It's `#[ignore]`'d and run ALONE in its own CI step
(`cargo test -p turbo-dom churn_alloc_gate -- --ignored`) because `CountingAlloc` is a process-
global allocator that a parallel test would pollute. Don't loosen either threshold to pass a change.

**Complexity gates (CI jobs `complexity / rust (cc <= 9)` and `complexity / js (cc <= 9)`).**
Both jobs are blocking. The Rust gate scans tracked `.rs` files except
`crates/turbo-dom-browser-env/`; the JS gate scans the npm runtime under `src/`.
Browser-env remains excluded from both scans after build-breaking extractions were
reverted (#490), so the whole-repository #379 goal remains incomplete. Do not describe
that binding as an upstream copy: this repository owns and edits it. Chrome-control
probe edits require regenerating their source-hashed controls.

Rust is measured by turbo-html2pdf's `cc-check` (`match` counts once;
`if`/loops/`?`/`&&`/`||` add 1; closures are scored separately), installed with CI's pin:
`cargo install --locked --git https://github.com/miaskiewicz/turbo-html2pdf --rev
923c89f791f3a89cb089a59626a25cef0a9cbd5f cc-check`.
JS uses oxlint's ESLint-compatible `complexity` rule, pinned to `oxlint@1.87.0`
through npx. Neither gate has a per-function allow-list or baseline. Never raise
its limit to make a change pass. turbo-html2pdf's own crates retain cc < 6.

## Releasing (`vX.Y.Z`)

Follow [PUBLISHING.md](./PUBLISHING.md). Versions must agree across npm, Cargo,
lockfiles, generated WASM packages and the README. Run the full documented gates,
merge the green release PR with a merge commit, and create an annotated tag on
that actual merge commit. Pushing the tag runs `publish.yml`: turbo-dom-v8, turbo-dom,
turbo-dom-layout, turbo-dom-raster, turbo-dom-browser-env (crates.io, in that order) and npm;
only do this with explicit release authorization. This repository has no PyPI
package or publish workflow.

## Architecture

- `src/core.rs` — the only place html5ever is touched. `parse_html_document`,
  `parse_html_fragment_context`. Returns `core::Node` (plain, no binding deps).
  `parse_html_soa` (napi `parseBuffer`) builds through `Arena`, an index-linked tree sink
  read into the `Soa` in one pass (0.8.6); a document mentioning `<selectedcontent>` keeps
  the `RcDom` path for `fill_selectedcontent`. `arena_soa_equals_the_rcdom_soa` asserts both
  paths build identical buffers, so a sink change must keep `RcDom`'s semantics.
- `src/lib.rs` — feature-gated front-ends: `napi-bind` (default), `wasm-bind`, the Phase-1
  `wasm-runtime` spike (`src/spike.rs`). The napi/wasm ones
  are thin `From<core::Node>` / serde conversions — keep logic in core, not here.
- `crates/turbo-dom` — **the Rust-native DOM runtime** (the published crate). A
  pure-Rust port of `src/runtime/` for in-process **Rust** consumers (zero JS boundary → ~2.7×
  the JS runtime; a JS-side WASM boundary measured 0.55×, so this is Rust-only). Same load-bearing
  design as the JS runtime: lazy COW `Tree` over the SoA (`tree.rs`, `version` counter = cache key),
  selectors + version-cached queries (`query.rs`), partial `getComputedStyle` memoized per version
  (`cascade.rs`), event dispatch with the listener-less fast-skip (`events.rs`), serialize, shadow DOM,
  plus `color`/`css_values`/`cssom`/`svg`/`file`/`canvas`/`custom_elements`/`location`/`mutations`/`node_ref`.
  Test-only harness: `dump.rs` (html5lib tree-dump) + `conformance.rs` (direct gate, 100% since turbo-dom#104) +
  `bench.rs`/`gauntlet.rs`. Coverage-gated in CI (floor raised by the coverage phase). Don't expose rtdom to JS (the boundary loses);
  the JS path stays `src/runtime/`.
- `crates/turbo-dom-browser-env` — the rtdom <-> V8 browser binding (moved from turbo-test
  @cb5c64e; `scripts/verify-copied.sh` re-derives that one-time move for review; its Chrome-control
  collectors moved into the crate's `scripts/` in S5, `scripts/verify-copied-collectors.sh`). Shared by
  turbo-test and turbo-surf; features `host-internals` (doc-hidden host access),
  `test-support` (probe/control consts), `native-sdk-frame-read` (interceptor mode source).
  Needs a V8 archive (`RUSTY_V8_ARCHIVE`). Lint-exempt by design (`#![allow(unused, clippy::all)]`);
  see its README. The shared `zoom` grammar lives in base `rtdom::css_values`.
- `crates/turbo-dom-layout` — the native HTML/CSS layout engine (style cascade, block/inline/
  flex/grid/table/multicol layout → `Fragment` galley, fonts, image sizing, layout snapshots,
  `layout_html`). Relocated verbatim from turbo-html2pdf-core 0.3.9 (S1); turbo-html2pdf-core
  depends on it and re-exports it at its old paths. Since S2 the cascade styles a turbo-dom
  `Tree` directly (`style::TreeView` + `Roots::{Detached, Document}`; since P5b the HTML
  drive styles the whole document like Chrome — head `<style>`s, real `<html>`/`<body>` boxes
  with `body { margin: 8px }`, root-relative `rem`, canvas background; turbo-html2pdf#29;
  since turbo-dom#245 its PDF metric path (`layout_html`/`layout_boxes`) also takes Chrome's
  line box model — baseline-aligned lines with the block strut, inline elements as inline
  boxes, the quirks-mode line height quirk — unless `LayoutOptions::flatten_inline_elements`); html2pdf's `t:` directives are opaque `MarkerKind` markers
  from a caller classifier, and its PDF switches are runtime `LayoutOptions`/`StyleOptions`
  (no PDF features here). Since S3b selectors parse and match with turbo-dom's engine
  (`style::RuleSelectors` = `parse_for_cascade`; the scope `style::Navigator` implements
  turbo-dom's `Navigator`: element/text nodes — stripped non-visual elements still count for
  selectors, turbo-dom#25 — Detached cutoff, the document scope, marker type keys);
  html2pdf's old `style/selector.rs` is gone. `scripts/verify-copied-layout.sh` checks the S1
  tree (`VERIFY_REF`) against the source commits; later edits are reviewed changes on top.
  Since S4 `live` is the live-DOM input ("surf mode"): turbo-surf's CSSOM-View layout styles
  the page's own composed `Tree` (embedder-supplied composed children, pre-matched rules,
  inline overrides) under the copier's exact budgets/errors, with no copy; `cssom_view`
  holds surf's pure geometry modules (metrics, hit, scroll, visibility, inline, text, range,
  the `Composition` scope graph). Since P5b-W1 live tables give rows and row groups boxes
  with used metrics and shrink auto widths, `position:absolute/fixed` blockify and stay in
  their inline run, and unsupported inline constructs fail per element
  (`LayoutSnapshot::unsupported_inline_geometry`; turbo-surf#31/#36, Chrome control
  `scripts/live-geometry-chrome-control.mjs` -> `src/live/chrome_tests.rs`; the scroll /
  visibility / caret / Range reads: `scripts/cssom-view-chrome-control.mjs` ->
  `tests/fixtures/cssom_view_chrome156.json`, asserted in `cssom_view::{scroll, visibility, text, range}`).
  Since turbo-dom#295 `position: sticky` (`layout::sticky`) sticks to the nearest scroll
  container's content box (the viewport's only when there is none; the root's and a
  propagated body's overflow are the viewport's); layout shifts for the unscrolled state and
  records `LayoutSnapshot::sticky_constraint`, and `scroll::scroll_translation` /
  `scroll::sticky_offset` re-solve it under the embedder's scroll offsets (live control
  `sticky-inline-*` / `sticky-more-*`).
  Since turbo-dom#190 an RTL block container places its block children from the right
  (the UA maps `dir`; `direction` inherits), an RTL scroller overflows to the left with
  offsets `ScrollMetrics::min_x..=0` (`scroll::inline_alignment` swaps start/end for
  scrollIntoView), and a quirks-mode live document follows the line height quirk (the
  style pass marks it with `style::QUIRKS_LINE_HEIGHT`; since turbo-dom#238 the static
  `style_html_tree` marks a BackCompat document too). Since turbo-dom#234 `vertical-rl` /
  `vertical-lr` lay out through a logical-coordinate layer (`layout::writing`): a box whose
  writing mode differs from its parent's (`LayoutBox::writing_root`, an independent formatting
  context) is laid out in its own inline/block space from a relabelled copy of its subtree
  (`height` = inline size, physical sides renamed; orthogonal `auto` inline sizes fit the
  available size, CSS Writing Modes 4 §7.3) and its fragments / used metrics map back, so lines
  break at the vertical inline size like Chrome; `TextLine::vertical` runs paint turned a
  quarter clockwise (raster PNG + SVG) and a vertical-rl scroller scrolls from the right. Chrome
  controls: `live_geometry_chrome156.json` `vertical-*`, `scripts/vertical-text-chrome-control.mjs`
  -> turbo-dom-raster `tests/vertical_text_chrome.rs`. Since turbo-dom#239 flex / grid /
  table boxes, atoms, `<img>` / `<svg>` / `<iframe>` (physical intrinsic or default size turned),
  `direction: rtl`, floats, absolute boxes, orthogonal flex/grid items, table cells and inlines
  (atomic, `writing::layout_root_sized` / `orthogonal_extent`) lay out in the logical space; a
  vertical line aligns on the central baseline (`writing::central_baseline`, Blink's
  `kIdeographicBaseline`); upright text (`inline::UprightText`: CJK under `mixed`, all under
  `upright`) advances by ascent + descent and paints turned back (`TextLine::upright`, raster
  `vertical_upright_tests.rs` in the Ic Fixture face); vertical Range rects / carets turn the
  line frame (`text_geometry::turn`). Since turbo-dom#252 `<canvas>` / `<video>` /
  `<audio controls>` / `<object>` / `<embed src>` are inline replaced boxes on both paths and in
  every writing mode (`boxgen::media_source`: Chrome's default sizes, canvas `width`/`height`
  attributes as natural size, video poster; no fallback content; frame + background painted;
  a canvas's embedder-supplied content — raster `ScreenshotOptions::canvases`, layout
  `canvas_image_name` — fills its content box per `object-fit` / `object-position`, turbo-dom#291,
  `canvas_content_chrome156.json`;
  `live_geometry_chrome156.json` `media-*`, raster `paint_chrome156.json` `media-*`). Since
  turbo-dom#239 form controls take Chrome 156's `html.css` UA (13.333px control font, inset /
  outset frames, flow-relative padding and range / colour sizes via the internal
  `-internal-ua-padding` / `-internal-ua-size`) and font-derived intrinsic sizes
  (`layout::form_controls`: text field `size`, textarea `cols`/`rows`, menu list widest option),
  and lay out vertically in vertical modes; nothing fails with `UnsupportedVerticalWriting` any
  more (`form-*` controls). Since turbo-dom#255/#257 they paint Chrome 156's native appearance
  with galley boxes, and a menu list's / colour well's baseline follows Chrome; `<input type=image>`
  is a replaced image control without a frame (#258). Since turbo-dom#293 `<progress>` / `<meter>`
  are native controls too (`-internal-ua-css-size`, kept under `appearance: none`), a checkbox
  carrying `INDETERMINATE_ATTR` (a live embedder's script-set flag) paints Chrome's dash, and
  vertical-mode controls stay native (drawn in their logical space; glyphs `form_paint::upright`);
  since turbo-dom#292 `<audio controls>` paints Chrome's panel (`layout::media_paint`; controls:
  raster `form_native_chrome156.json`). Since turbo-dom#398 PR-C1 / PR-C2 / PR-D a `BoxKind::Block`
  with a non-`auto` `column-count` / `column-width` is a multi-column formatting context
  (`layout::multicol`, CSS Multicol 1): an independent formatting context whose in-flow
  children flow into equal-width column strips of the content box per Chrome's widen rule
  (`used_count = floor((W + gap) / (width + gap))`). PR-C2 adds fragmenting `column-fill:
  balance` — `col_h = min(content_h / used_count, definite_height)` per §7.3 pseudo-
  algorithm, a block whose height would overrun the remaining space in the current column
  is cut at the boundary and the tail flows into the next one, and a block that cannot
  fit inside `used_count` columns opens a new strip at `col_index * (used_width + gap)`
  with no upper bound (Chrome's overflow columns, visible past the container when
  `overflow: visible`). A fragmented block's `data-cid` reports the UNION rectangle of
  its column fragments (Chrome's `getBoundingClientRect` contract). The `columns:
  <width> <count>` and `column-rule: <width> <style> <color>` shorthands ride the
  cascade's shorthand expansion (`font` / `list-style` / `border-radius` / `background` /
  `columns` / `column-rule`). Control:
  `tests/multicol_chrome.rs` + `tests/fixtures/multicol_chrome156.json`; all 8 Chrome 156
  cases (`basic-2col-equal`, `basic-3col-with-gap`, `column-width-driven`,
  `columns-shorthand`, `mixed-child-heights`, `overflow-at-column-height`,
  `nested-multicol`, `floats-inside-column`) assert within 0.5 px. Since turbo-dom#398
  PR-D the multicol container also emits `FragmentContent::ColumnRule { style, color }`
  fragments between adjacent columns: rule width = `column-rule-width` clamped to the
  gap (Blink's multicol painter never paints outside the gap), height = the balanced
  column content height; `currentcolor` resolves to the container's `color`. Painted
  by turbo-dom-raster for styles `none` / `solid` / `dotted` / `dashed` / `double`
  and — since turbo-dom#419 — `groove` / `ridge` / `inset` / `outset` as two
  equal-width shaded halves of the rule's inline axis (`groove`/`outset` =
  left dark + right light, `ridge`/`inset` swap them) via
  `layout::value::border_style_colour` (raster `multicol_rule_chrome156.json`). Since turbo-dom#398 PR-E a child with `column-span: all` breaks the
  flow: pre-span and post-span runs each become their own sub-flow balanced
  over `used_count` columns, and the span-all child places at the
  container's full content inline size (CSS Multicol 1 §6). `column-span: all`
  is gated on the kid being in-flow — an out-of-flow (`position: absolute` /
  `fixed`) or floated kid that declares it is ignored, per §6.1 "A spanning box"
  (R2 layout M1). The SAME in-flow gate also applies to `break-before: column` /
  `break-after: column` / `break-inside: avoid | avoid-column` (R4 H3): abspos /
  floated kids are not in the column flow and contribute zero to column-break
  analysis — `fits_in_count` ignores their break flags, matching Chrome. `break-before:
  column` / `break-after: column` force a column break; `break-inside: avoid`
  / `avoid-column` pushes a child that would fragment into a fresh column
  (when it fits in one — CSS Fragmentation 3 §5.2 "may ignore the value"
  otherwise). `page` / `avoid-page` are pagination's concern (turbo-html2pdf)
  and stay no-ops here. The `break-{before,after}` classes are read through
  the central `layout::value::break_rule_of` parser, which returns one of
  `BreakRule::{Auto, Avoid, AvoidColumn, Page, Column}` so the multicol flow
  and the paginator see the same rule set and never collapse a column break
  into a page break (turbo-html2pdf#69). The balancer becomes a 30-step binary search for the
  smallest `col_h` at which the break-aware flow fits in `used_count` columns,
  capped by the container's definite height (a capped `col_h` smaller than
  the break-aware minimum accepts overflow strips past `used_count`). The last
  in-flow column is end-aligned at `cx + cw - used_width` (Chrome's Blink
  multicol), not `(used_count - 1) * stride`; the two agree on a pure-float
  path but the stride formula would drift by up to 1/64 px if `used_width` is
  ever rounded to Chrome's LayoutUnit grid (R2 layout M3). Six
  new Chrome 156 cases cover it: `span-all-simple`, `span-all-balance`,
  `break-before-column`, `break-after-column`, `break-inside-avoid`,
  `break-inside-avoid-fits-anyway`.
  The
  flow-relative `border-*-*-radius` corners map with the sides (turbo-dom#253). Since turbo-dom#238 inline layout is UAX #9 bidi
  (`layout::inline::bidi`): levels per paragraph from the text plus each inline box's
  `unicode-bidi`/`direction` as formatting characters (for inlines the static path
  flattens — `flatten_inline_elements` — it emits them as zero-width text items), segments shaped in their level's
  direction (`FontFace::shape_in`), lines broken in logical order then reordered (L2;
  a line's hanging trailing space keeps the preceding character's level), inline-box
  decorations on their physical sides with a box split per contiguous visual run
  (and, for an embedding/isolate/override, per level), `dir=auto` first-strong
  direction, `unicode-bidi: plaintext` paragraphs, Blink's caret hit-test adjustment at
  run boundaries (`text_carets::bidi_adjusted`) and an RTL root (the body's direction)
  scrolling the viewport `min_x..=0`. Chrome controls: `tests/fixtures/bidi/` (fixture
  fonts incl. Noto Sans Hebrew / Arabic) and the paint control's `bidi-*` pixels. Since S5 the legacy owned `Node` input is gone (`node.rs`,
  `markup.rs`, `style_tree*`; `Tag`/`Attr`/`MarkerKind` live in `tag`); the
  `snapshot_*live_tree*` entries take a `StyleInput`. `image` is the ONE image layer: the
  header size probe (`ImageResolver::intrinsic`), the shared PNG decode (`PngFrame`: PDF
  native samples / raster RGBA = `image::to_rgba8` exactly) and, under `svg-rasterize`, the
  one SVG rasterizer (`svg::rasterize(bytes, scale, Oversize)`: PDF 2x clamp, raster 1x
  reject); since P5b it also reads EXIF orientation —
  `Intrinsic::orientation`, laid out displayed unless `image-orientation: none`, painted via
  `ImagePlacement::orientation`; turbo-html2pdf#30); `border-radius` is Chrome's per-corner elliptical model:
  `BorderRadii` on `FragmentContent::Box` (overlap-scaled; inner radii via `inset`), logical
  corners mapped in `value::corner_radius_values` and relabelled with the sides in
  `writing.rs`; `Fragment::overflow_clip` is the padding box an `overflow` clips descendants
  to (turbo-dom#253, `paint_chrome` `radius-*` controls; raster geometry in `rrect.rs`); both probes follow Blink's size points for
  cut-short bodies and SVG images need an SVG-namespace root (turbo-dom#59,
  `scripts/image-truncation-chrome-control.mjs`). `layout::list_marker` generates `::marker`s
  (counters, counter styles, symbol shapes, outside/inside placement; turbo-dom#128,
  `scripts/list-marker-chrome-control.mjs`): a marker is a sourceless fragment under its list
  item, `LayoutSnapshot::list_marker_owner` maps it to the item for hit testing. `FontRegistry::system(policy)` is the process-wide system-font load. The
  `test-support` feature (`test_support`) carries the font fixtures, `ComputedStyle` pairs
  and test-only tree literals for this crate's and turbo-html2pdf-core's tests (the crate's
  own integration tests enable it through a self dev-dependency).
- `crates/turbo-dom-raster` — synthetic screenshots: paints the layout galley to PNG/SVG
  (tiny-skia / SVG), canvas op-log replay, `gpu-metal` WebGL. Page text is painted like
  Chrome 156 on macOS (`glyph_raster.rs`, turbo-dom#266, #331): exact-area coverage of
  the outline grown by a `0.0045 * size` px box (each edge `d * (|nx| + |ny|)`, concave
  points a little further) and lifted `d + 0.03` px (CoreText smoothing), Skia subpixel
  pens, and an edge transfer by Skia's 3-bit text luminance (linear for dark text from
  28px, a little darker below, lighter for white); the SVG painter emits the same grown
  outline with Skia's gamma-1.8 pre-blend as an `feComponentTransfer` alpha table, one
  `glyph-lum<class>` filter per luminance class (turbo-dom#294; resvg's quarter-step
  anti-aliasing lands nearer Chrome with it). The residual vs Chrome is pinned per case by
  `tests/glyph_coverage_chrome.rs` (`scripts/glyph-coverage-chrome-control.mjs`); what is
  left is Chrome's grid-dependent vertical geometry below about 20px and glyph-specific
  vertical offsets (the 40px `g` bar, `paint_chrome.rs` probe (28,44)). Relocated verbatim from
  turbo-surf-raster 0.5.5 (S1). Decodes images through turbo-dom-layout's image layer (PNG,
  SVG at 1x) and the `image` crate (JPEG/GIF/WebP/BMP/ICO/CUR, resize, PNG re-encode for
  SVG `data:` URIs), AVIF via `turbo-dom-rav1d` (turbo-dom's generated rav1d 1.1.0 fork with an unwinding C ABI,
  `crates/turbo-dom-rav1d`, turbo-dom#535) under the off-by-default `avif` feature (P5b
  turbo-surf#30) and JPEG XL via `jxl-oxide` under the off-by-default `jxl` feature (P5b
  turbo-dom#45; the size/orientation probe is in turbo-dom-layout, every build); `image_paint::shared_layer_tests` gates it byte for byte against the old
  decode over `tools/parity` image inputs. 100% line coverage in its default / `avif` / `jxl`
  configs (CI gate 100 each; Chrome 156 controls `paint-`, `canvas-ops-` and
  `raster-avif-chrome-control.mjs` back the pixel tests).
- `harness/` — JS conformance tooling (dat parser, serializer, runner). All unit-tested.
- `src/runtime/` — the lazy COW DOM + window (Layers 2–5). `index.mjs` exports
  `createEnvironment(html)` → `{ window, document, reset, touched }`. Nodes inflate lazily
  from the parser tree and memoize for identity (`dom.mjs` `Document.__inflate`); the window
  Proxy (`window.mjs`) self-replaces lazy globals and traces touched ones. Selectors read the
  internal `node.__children()` array, NOT the live `childNodes` Proxy. Honest stubs in
  `stubs.mjs`; custom elements (state, registry, upgrades, lifecycle callbacks) in
  `custom-elements.mjs`, hooked into `dom.mjs` only once a registry exists (`Document.__ceRegistry`;
  `null` = hooks armed without a registry, for a document a custom element was adopted into).
  Reactions are queued per element and run when the outermost DOM call returns ([CEReactions]):
  each DOM call that can queue them re-enters itself through `withReactions(METHOD.x, …)` when
  `ceScope(doc)` — one predicted-false read otherwise; a new such DOM path needs the same gate
  (turbo-dom#29 item 4). Two deliberate non-honest areas (both test-time only, see notes below):
  the partial style cascade in `cascade.mjs`, and the **synthetic geometry** in `dom.mjs`
  (`getBoundingClientRect`/offset/client/scroll **size** are non-zero — positions stay 0 —
  because honest-zero deadlocks React's measure→setState→re-measure loop). Validated by `test/differential.test.mjs`
  (jsdom oracle + happy-dom), `test/gauntlet.test.mjs` (RTL unmodified), `test/runtime.test.mjs`.
- **Parser binding is a lazy registry** (`parser.mjs`): `getParser()` resolves once —
  injected binding (`setParser`/`globalThis.__TURBO_DOM_PARSER__`) → mode
  (`setParserMode`/`createEnvironment({parser})`/`TURBO_DOM_PARSER` env) → auto (native
  `index.js`, then `pkg/` wasm). `node:module` is a GUARDED top-level await so the module
  LOADS in a bare V8; with an injected parser the Node loaders never run. Call sites use
  `getParser().parseBuffer(…)` (memoized, ~free). Two wasm builds ship: `pkg/` (nodejs
  target, used by the auto-fallback) and `pkg-web/` (web target, node-free `initSync` — the
  `./parser-wasm` export for embedders). Don't re-add a hardcoded `require('../../index.js')`.
- **SVG props are on a real `SVGElement extends Element`** (`svg.mjs` wrappers): svg-namespace
  elements expose `className`→`SVGAnimatedString`, geometry (`width`/`x`/`r`/… in
  `SVG_LENGTH_ATTRS`)→`SVGAnimatedLength` (`.baseVal.value` number; `valueOf` so the wrapper
  coerces numerically), `viewBox`→`SVGAnimatedRect`, plus honest `getBBox`/`getCTM` stubs.
  Wrappers are built lazily on access (live over the attribute, no snapshot). `newElement()`
  picks the subclass by ns at every construction site (inflate/innerHTML/cloneNode/createElementNS)
  — HTML elements stay plain `Element` (no SVG getters, no regression, no hot-path cost).
  An element's `__ns` is `''` (HTML), `'svg'`, `'math'`, or — only from `createElementNS` in any
  other namespace — `'ns:' + URI` (`'ns:'` = the null namespace), so "HTML or not" stays one
  string test; `__prefix` exists only on prefixed elements (turbo-dom#29 item 1).
- **CSSOM is minimal + test-time only** (`cssom.mjs`): `<style>.sheet` (lazy `__sheet`, only
  emotion-touched styles allocate one) + live `document.styleSheets` + `insertRule`/`deleteRule`.
  `insertRule` bumps `Document.__version` (via owner `__touch()`), and `cascade.mjs` reads
  `style.__sheet.cssRules`, so CSS-in-JS injected rules flow into getComputedStyle. Plain
  documents/hot paths never read `__sheet` (undefined) — zero cost. Don't make `.sheet` eager.

## Non-obvious things (read before editing)

- **Field naming:** napi `#[napi(object)]` camelCases fields. Rust `public_id` → JS `publicId`,
  `node_type` → `nodeType`. The serializer reads the **camelCase** JS names.
- **Scripting flag is OFF** (`opts()` sets `scripting_enabled: false`) to match html5lib-tests'
  default, so `<noscript>` content is parsed as markup, not rawtext. Don't flip it.
- **`<template>` content** is NOT in `children` — html5ever puts it in `template_contents`.
  `walk()` appends it as a synthetic `nodeType 11` `content` fragment node. html5lib prints it
  as the literal word `content`. In the JS runtime that fragment (and every template's
  contents — created lazily by the `content` accessor) belongs to the document's inert
  "template contents owner document" (`Document.__templateDocument()`: no window, no custom
  element registry, so contents and their clones never upgrade). It shares the document's
  buffer, so contents move to and from the document by switching owners (`rehome`), still
  lazy; `template.innerHTML` parses into the contents, `cloneNode(true)` clones them, and
  `importNode` clones into the importing document (`__clone(doc, deep)`; turbo-dom#29 item 3).
- **Foreign content:** elements carry `namespace` ("svg"/"math", else ""); foreign attrs carry
  `prefix` ("xlink" etc). The serializer renders `<svg svg>` and `xlink href="…"`.
- **`<?…>` has two modes (turbo-dom#135).** html5lib-tests (every conformance gate, html5ever,
  the default rtdom parse) make it a bogus comment; Chrome 156 parses `<?target data?>` as a
  ProcessingInstruction. The Chrome mode lives only in the UTF-16 unit tokenizer
  (`TokenizerOpts::processing_instructions`, a marker-prefixed comment token turned into a PI on
  import), switched on per tree (`Tree::set_processing_instructions` /
  `parse_utf16_with_processing_instructions` / `parse_utf16_with_source_positions_and_processing_instructions`)
  — browser-env does so for all its documents, loaded pages included. Inputs
  with `<?` then skip the scalar fast path. Chrome control: browser-env
  `processing_instructions_chrome156.json`.
- **Fragment context:** `parseFragment(html, context)` where context is `"td"` or namespaced
  `"svg path"` / `"math ms"`. Empty → body.
- **Hot paths are allocation-free — keep them that way.** `querySelectorAll`/`querySelector`/
  `getElementsByTagName`/`getElementsByClassName` and selector matching MUST NOT allocate per
  element: no `el.classList` (allocates a ClassList + splits), no `Array.find`/`.some`/`.filter`
  closures, no regex, no per-node filtered child arrays. Use the `hasClass`/`elHasClass`
  whole-word string scan, index loops over `__children()`, and the for-loop `getAttribute`.
  This is what made repeated-query throughput ~2.7× happy-dom at v0.1.55; a stray `classList`
  in a matcher tanks it.
- **Text-geometry tests name a repo font, never a host default.** A layout test that
  measures text (widths, line height, line pitch) lays out with
  `turbo_dom_layout::test_support::fixture_fonts()` (the repo's `assets/fonts` files:
  Liberation Serif / Inter / Fira Code, bound to `serif` / `sans-serif` / `monospace`) — not
  `load_system_fonts*`, fontconfig or the `bundled-fonts` feature — and its expected values come
  from Chrome 156 with the same file loaded through `@font-face` (at the harness's device scale
  factor; `scripts/fixture-font-chrome-controls.mjs` recaptures the block-in-inline, inline-border
  and iframe-sizing controls, at a real `--force-device-scale-factor=2`, since emulated DSF rounds
  font metrics in CSS pixels). Only tests of the host-font policy itself read installed fonts and
  stay `cfg(target_os = "macos")`: `native_serif_policy` (serif resolves to the physical Times
  face), `native_generic_families` (sans-serif resolves to Helvetica under both system-font
  policies, turbo-dom#259; bare `FontRegistry::new()` stays on the bundled Inter, a 20px line
  vs Chrome's 18px — see the turbo-dom-layout README), `original_text_units`' script-fallback comparison (CoreText picks the fallback face)
  and `host_font_advances_chrome` (system Times: AAT `morx` + legacy `kern` table, whose pairs
  HarfBuzz splits across both glyphs; `scripts/host-font-chrome-control.mjs`, turbo-dom#236);
  what they test is the host lookup, so fixture fonts would test nothing. Native advances follow
  Blink's font cache (`text::blink_font_size`: a font is built at `unsigned(size*100)/100`, HTML
  text at the device size) and `FontFace::blink_advances` (16.16 Skia advance + separately
  scaled shaper adjustments).
- **Rust selector engine = Chrome 156.** `rtdom/query.rs` (string API) and `query_utf16.rs` (UTF-16
  API; also parses any string selector containing `\`) are checked against
  `crates/turbo-dom/tests/fixtures/cascade_selectors_chrome156.json` (regenerate with
  `scripts/cascade-selectors-chrome-control.mjs`) and the selector rows of
  `rtdom_core_chrome156.json` (`scripts/rtdom-core-chrome-control.mjs`: comments, EOF closing,
  list items, `:-webkit-any()`, `:scope`, An+B limits; both engines). Selector source is
  CSS-preprocessed once (`rtdom/selector_source.rs` / `normalizeSource` in selectors.mjs).
  Behaviour changes there need a Chrome control.
  It is the ONE engine: `query_cascade.rs` (`parse_for_cascade` / `match_for_cascade`, matching
  generic over a `Navigator`; `LiveNavigator` = the DOM APIs' semantics: template content is
  a separate fragment, `:root` is the document element) also serves turbo-dom-layout's cascade
  (html2pdf PDFs, raster screenshots) and `rtdom::cascade`. `_checked` validity = Chrome's
  `querySelector` (the `parse_for_cascade` grammar). The npm JS engine `src/runtime/selectors.mjs`
  is kept in lockstep: `test/selectors-chrome.test.mjs` asserts the same fixture (every
  invalid selector throws `SyntaxError`). `:defined` reads `Tree::custom_element_state` (creation-time
  state unless an embedder — the V8 binding — reports an upgrade); the npm engine reads the same state
  from `src/runtime/custom-elements.mjs` (its registry upgrades / constructs like Chrome; both checked
  against `custom_elements_defined_chrome156.json`); `:fullscreen` / `:-webkit-full-screen` /
  `:-webkit-full-screen-ancestor` read `Tree::fullscreen_stack` (empty unless the binding reports
  one; the npm engine never matches them, turbo-dom#58); `rtdom::cascade` / `cascade.mjs` rank
  rules by each item's Selectors 4 `specificity()`. See `docs/selector-engine.md`.
- **CSSOM shorthands = Chrome 156.** `rtdom/css_shorthand/` (Rust: table, grammars,
  serializers, `longhand_value`, `DeclarationBlock`) serves turbo-dom-browser-env's
  `CSSStyleDeclaration`; the npm runtime's `src/runtime/css-shorthand.mjs` (+ `css-shorthand-table.mjs`)
  is its lockstep port behind `el.style` (`dom.mjs` makeStyle). Both are checked against
  `crates/turbo-dom/tests/fixtures/css_{shorthand,longhand}_chrome156.json` (regenerate the cases
  with `scripts/make-css-{shorthand,longhand}-cases.py`, recapture with the binding's
  `select-element-chrome-control.mjs`); change both together (turbo-dom#90, #97).
- **Selector parse cache** (`__selectorCache` in selectors.mjs) memoizes selector STRING → AST.
  Pure (DOM-independent) → no mutation invalidation. Never cache *results* without it.

## Benchmarks

```bash
npm run bench           # parse throughput (parseBuffer vs parse5/happy-dom/jsdom)
npm run bench:construct # per-file construction + surface-usage histogram
npm run bench:suite     # 200-file suite wall-clock; lazy-vs-eager nodes/window
npm run bench:query     # query-heavy DOM work (RTL-style) vs jsdom
npm run bench:wasm      # wasm vs native parseBuffer
npm run bench:all       # all of the above
```
The latest recorded npm-runtime benchmark is v0.8.2 (2026-11-10, darwin-arm64),
with the v0.1.55 baseline preserved in `docs/BENCHMARKS-history.md`. Neither is a
measurement of v0.8.3.
Conformance: 99.94% vs jsdom 97.03% vs happy-dom 37.35% (99.72% before turbo-dom#104).
- querySelectorAll/getElementsBy*/getElementById results are cached per (selector,
  Document.__version); a static querySelectorAll list is safe to reuse until the next
  mutation. cachedQSA/cachedQS + Document.__byTag/__byClass/__idCache.
- **Per-node memoized live views.** `childNodes`/`children` are cached on the node
  (`__childNodesList`/`__childrenList`) — correct because each reads `__children()` LIVE, so the
  cached object always reflects current state (no version key needed). Bonus:
  `el.childNodes === el.childNodes` is stable (spec-correct). Don't add a variant that snapshots
  the array at creation — must read through live.
- **getComputedStyle is a partial cascade** (`cascade.mjs`), NOT inline-only anymore. It resolves
  injected `<style>` rules (emotion/MUI `.css-HASH{…}`) + inline + specificity/order + **inheritance
  of a curated `INHERITED` set down the flattened tree** (so a `body{color}`/global rule cascades to
  descendants, and inheritance crosses the shadow host boundary). Memoized as `el.__computedStyle`
  KEYED ON `Document.__version` (`__computedStyle.__v`) — style mutations bump the version so the
  cache auto-invalidates (inheritance recursion is memoized the same way; `gcs(parent)` terminates
  at the root). Do NOT make it version-free/live again: the resolved map is a per-version snapshot.
  Still honest: only returns values from a REAL matched/inline/inherited declaration; unmatched props
  read `''` (never an initial value). Out of scope: every at-rule block (`@media`/`@supports`/`@layer`/
  `@container`/`@scope`/`@keyframes`) is skipped, `:hover`/state rules never match, pseudo-element rules
  never apply (a pseudo-element argument is ignored); values are returned as authored — no unit
  conversion, and `var()` / `inherit` / `initial` / `unset` come back verbatim, unresolved. **Colors ARE canonicalized to
  `rgb()/rgba()`** (`color.mjs`, shared with inline `el.style` read-back) — computed resolves named
  colors too, inline keeps them as authored, matching browsers so `toHaveStyle` color assertions
  compare equal. Bare-0 lengths → `0px`. ZERO hot-path cost — only test-time getComputedStyle/`el.style`
  calls build the index; parse/query/match/events never touch it.
- **Synthetic geometry** (`dom.mjs` `synthWidth`/`synthHeight`, since v0.2.3). Honest-zero
  `getBoundingClientRect`/offsets deadlock layout-driven React (MUI Popper/autosize/virtual
  lists): measure 0 → setState → re-render → measure 0 → ∞. So **size** is a cheap synthetic box
  model: block fills parent content width (root = `defaultView.innerWidth` || 1024); inline
  shrink-wraps text (`len*8`, capped at parent); height = stacked element-children or
  `lineCount*18`. **Positions stay 0** (top/left/offsetTop/scrollTop) — only size is faked.
  The three required properties: non-zero, **STABLE per DOM state** (so the measure loop sees the
  same value twice and settles), internally consistent (`right-left===width`, children fit
  parents). Memoized per node on `__rw`/`__rh` keyed by `Document.__version` (like
  `__computedStyle`) — width depends only on ancestors, height only on descendants (no cycle), so
  a mutation invalidates and recomputes. Test-time only; parse/query/match/events never call it.
  `matchMedia` (`stubs.mjs`) parses min/max-width/height + orientation and evaluates against the
  window viewport (feature-less queries stay `false`); `ResizeObserver`/`IntersectionObserver`
  fire their callback **once**, async, with one initial entry — never on a loop.
- **Injectable clock + virtual-time-drivable scheduler** (`window.mjs`, since v0.2.4). Honest geometry
  isn't enough: time-gated code (MUI Fade/Grow, react-transition-group: `progress=(now-start)/dur`)
  loops forever if the clock never advances. So (1) `setClock(fn)` (exported from runtime) installs a
  clock that `window.performance.now()` AND the **rAF callback timestamp** both read through `now()`;
  default null → real host clock (no change for vitest/jest). (2) `requestAnimationFrame` schedules via
  the **live `globalThis.setTimeout`** (not the module-captured host) with a **16ms** frame delay, so a
  render tier that owns `setTimeout` (a virtual-clock pump) catches every reschedule and advances time
  per frame. (3) `MessageChannel`/`MessagePort` are a **real built-in polyfill** (not a host
  passthrough) whose delivery also routes through live `globalThis.setTimeout` (delay 0 = a yield) — so
  React 19's scheduler (which posts its work loop through a MessagePort) runs in the owned/virtual
  queue, and a `MessageChannel` exists in the bare V8 isolate (host has none). `Date.now` is the
  embedder's to override — turbo-dom never shadows it. Pairs with turbo-crawl's virtual-clock drain.
- **`<style>.textContent` reflects rules injected via `sheet.insertRule()`** (`dom.mjs` textContent
  getter, gated on `this.__sheet` — a single predicted-false read, only ever truthy on emotion-touched
  `<style>`s). emotion "speedy" mode injects via `insertRule` without writing node text; browsers/jsdom
  still serialize those rules into `textContent`, so tests that scrape `querySelectorAll('style')` text
  see the injected CSS. Authored text + injected rules both appear. Plain `<style>`s (no `.sheet` ever
  accessed) read verbatim — zero cost.
- **dispatchEvent skips propagation when no listener is on the path.** One ancestor walk builds
  the path AND flags `hasListener`; capture/target/bubble loops run only if true (preClick +
  default actions still run). React fires thousands of listener-less events. **Non-Node
  EventTargets (turbo-dom#381):** `EventTarget.dispatchEvent` walks an embedder-settable
  parent hook (`ns.setEventTargetParent(target, fn)`, e.g. IDBRequest -> IDBTransaction ->
  IDBDatabase in surf) and runs capture / target / bubble with the same listener-less
  fast-skip; single-target dispatch (no parent hook) keeps the pre-#381 fast path.
  `composedPath()` inside a non-Node listener returns only `[currentTarget]` (Chrome 156's
  IDB contract). The non-Node path drains microtasks between listeners (turbo-dom#382) so a
  Promise queued inside one listener has settled before the next runs — the window dispatch
  (`invoke`) is unchanged. The per-listener drain is wrapped in
  `drainMicrotasksAcrossDispatch`: it saves and restores every dispatch-scoped field
  (`dispatching` / `currentTarget` / `eventPhase` / `path` / `target` / `stop` /
  `stopImmediate` / `trusted`) across the
  checkpoint, so a microtask that synchronously re-dispatches the same event object runs
  in its own scope and the outer dispatch resumes unchanged — matching Chrome 156's
  per-dispatch (not per-event) dispatch flag semantics (R2 V8 M3, R3 H1, R4 H1/H2). R3 H1
  added `stop` / `stopImmediate` to the save set: the outer `dispatchTarget`'s `finally`
  unconditionally resets them, so an inner nested dispatch (from a microtask) would
  otherwise wipe an outer listener's `stopPropagation()` and the outer bubble phase
  would run. R4 H1 extends the drain to CLEAR `stop` / `stopImmediate` BEFORE the
  checkpoint — not just save/restore — so a nested re-dispatch starts fresh;
  `dispatchTarget`'s entry writes the other dispatch-scoped fields but not these two,
  relying on the previous dispatch's finally to reset them, so without the clear the
  inner `dispatchMulti` would bail on its capture loop's first stop guard and skip
  AT_TARGET and bubble as well. R4 H2 adds `trusted` to the save set because
  `dispatchTarget`'s entry writes it from the `host` parameter but no finally restores
  it: a trusted outer whose microtask re-dispatches via `target.dispatchEvent`
  (non-host) would otherwise leave the outer's bubble listeners seeing
  `event.isTrusted === false`.
- **Shadow DOM is pay-for-what-you-use, gated on `Document.__hasShadow`** (set by the first
  `attachShadow`; armed eagerly for declarative `<template shadowrootmode>` in `index.mjs`, behind
  a `'shadowroot'` substring check on the HTML). Until then every hot path runs byte-for-byte as
  before: dispatch takes the flat walk (one predicted-false read), the cascade resolves against the
  document, `querySelector`/`getElementsBy*` never see shadow content (the host's `__children()`
  simply doesn't include it — encapsulation is free). Do NOT ungate any of this or move shadow
  retargeting/scoped-cascade work above the `__hasShadow` branch. `ShadowRoot extends
  DocumentFragment`; `__isShadowRoot`/`host` are duck-typed so events.mjs needs no dom.mjs import.
  Slots/`assignedNodes`/`:host`/`::slotted`/inheritance are all computed on demand (test-time only).
- **Cache invalidation = Document.__version.** EVERY mutation must bump it: notifyMutation
  bumps it unconditionally (insert/remove/setAttribute), and __touch() covers direct __kids
  rewrites (innerHTML/textContent/replaceChildren). If you add a new mutation path that
  bypasses these, bump __version (call `__touch()`; never `+ 1` by hand) or queries go stale.
  Version values come from ONE process-wide counter (`VERSION` in dom.mjs), so a node adopted
  into another document can never match a cache entry keyed on its old document's version;
  cross-document insertion adopts (`adopt()`: re-home, bump the old document). Covered by
  test/liveness.test.mjs "query/getElementById caches invalidate on mutation" and
  test/adoption.test.mjs.
- `getByLabelText` was O(n²) (element.labels → getElementsByTagName('label') per element);
  the caches took it 1342→~270µs.
Benchmark numbers live in docs/BENCHMARKS-history.md (README links it) — re-measure against jsdom AND happy-dom if you touch hot paths; never extrapolate.
- **Parse memoization (index.mjs `parseBufferCached`).** The SoA buffer is READ-ONLY — every
  mutation goes to a Document's own `__kids`/`__attrs`/`__cache` overlay, never the buffer — so
  the same buffer backs many Documents. Suites call setup with the same shell HTML per file →
  parsed once, reused (near-free createEnvironment). Realistic suite ~45× happy-dom / ~130× jsdom.
  If you ever write THROUGH to the buffer typed arrays, this breaks — don't.
- **Lazy attrs.** Buffer-backed elements leave `__attrs` undefined + store `__attrIdx`; the array
  builds from the SoA on first attribute touch (`__buildAttrs`, guarded by `?? (this.__attrs = …)`).
  Traversal-only nodes never build attrs. Every `__attrs` read site must keep the guard.
- **Lazy listeners.** `EventTarget.__listeners` starts `null` (most inflated nodes never get a
  listener) and is created on first addEventListener. Every read must null-guard
  (`this.__listeners && …`); dispatchEvent + removeEventListener already do.
- **Live-collection index fast path.** `collections.mjs` detects numeric indices by first charCode
  (48–57), not a `^\d+$` regex, and puts the index path first (hottest: `coll[i]`). `getArray()`
  is called only when needed.

## Conformance gate

`test/conformance.test.mjs` locks the rate ≥ 99.5% AND asserts **zero non-`<select>` failures**.
On `html5ever` 0.39 the 1 remaining miss is a bleeding-edge `<select>`-family proposal
(`<input>`/`<button>`-in-select) the newest html5lib-tests track but the crate hasn't adopted;
the `<selectedcontent>` ones pass since turbo-dom#104 (`core::fill_selectedcontent` completes
markup5ever_rcdom 0.39's broken clone step after parsing, Chrome 156 control rows in
`rtdom_core_chrome156.json`). If a failure appears whose input has no `<select>`, it's likely a
marshaling/serializer bug in THIS repo and the test will fail loudly. Investigate before
touching the threshold. To improve further: bump `html5ever` (picks up upstream fixes) — never
by loosening the serializer to match.

## Adding a node-type or field

1. Add to `core::Node` (+ all construction sites: walk, fragment root, template content node).
2. Mirror in `src/lib.rs` `JsNode` + the `From` impl (and it flows to wasm via serde).
3. Handle it in `harness/serialize.mjs` `serializeNode`.
4. Add a Rust unit test (`src/core.rs`) and a serializer unit test (`test/serialize.test.mjs`).
