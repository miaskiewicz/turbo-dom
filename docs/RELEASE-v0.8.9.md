# v0.8.9 release notes

Release candidate. All DOM-family crates and the npm package move to **0.8.9**;
`turbo-dom-v8` stays at 158.0.0, `turbo-dom-tiny-skia` at 0.11.4 and
`turbo-dom-rav1d` at 1.1.0 (independently pinned). Held for validation in
turbo-surf, turbo-test and turbo-html2pdf before tag/publish.

Consumer-facing changes and the one required adaptation are in
[docs/MIGRATION-v0.8.9.md](MIGRATION-v0.8.9.md). Perf method, A/B numbers and the
rejected experiments are in [docs/benchmarks/experiments-0.8.9.md](benchmarks/experiments-0.8.9.md).

## npm CSS backend — rust path sped up substantially; js stays the default

The `cssBackend: 'rust'` path was ~+14% wall / +18% cpu slower than the js backend at v0.8.8
on a real vitest suite. 0.8.9 narrows the *wall* gap, but the backend is **not at parity**, and
the gap widens with how CSS-heavy the suite is. On the `bench/vitest-css` harness (one worker,
v0.8.9 js vs rust): a normal `test-vitest` suite runs rust ~1.1× wall / ~1.1× cpu with the
**DOM/CSS tests-phase ~2× the js backend**; a getComputedStyle-heavy suite runs rust ~1.7× wall
/ ~1.5× cpu with the **tests-phase ~4×**. Total wall is diluted by vite transform + env setup
(~0.75 s/run, backend-independent, ~70% of a js run), so the wall multiple is load-sensitive and
smaller than the execution multiple — earlier "roughly a wash" readings came from lighter suites
on a less-loaded machine. Because the DOM/CSS **tests-phase stays ~1.7–4× the js backend**
depending on CSS load, **`cssBackend` stays `'js'` by default** — rust remains opt-in.
Cumulative wins, all gated to the certified default adapter (`trustRenderToken`); turbo-surf's
generic shared adapter is untouched:

- **Certified-invalidation warm cache** — a frozen, ===-stable `renderToken` from the
  runtime's document style checkpoint drives the shared factory's result cache; one document
  capture per version is reused across distinct-element reads (readContext env/preferences
  fast-path, capture reuse hardened to only commit a clean codec run, warm token dropped for
  adopted stylesheets / shadow adopted sheets).
- **Batch resolve-all-per-version (G1/B1/B2)** — a cold read at a version resolves every
  element in one backend crossing and later elements reuse the decoded output (N→1 crossings).
- **Trust-gated lazy computed-style decode** — the trusted proxy owns units and defers the
  per-property string build to first read (only read properties are stringified); the
  untrusted (surf) path keeps the hardened eager `defineProperty` ownership byte-for-byte.
- **E7 per-element cross-version signature memo** — a repeat render of an element whose
  per-element signature matches an earlier render reuses the materialized row, skipping the
  backend resolve. Soundly gated: the feature gate is an **allowlist** of signature-bound
  pseudo-classes (own captured state + `:root`/`:focus` + `:lang` + structural), so any pseudo
  reading uncaptured state (`:valid` / `:target` / `:placeholder-shown` / `:indeterminate` /
  `:dir` / media state / …) or any unknown/future pseudo disables the memo rather than serve a
  stale value.
- **E8 per-read result-key memo** — the result key is encoded once per version on the reused
  context identity instead of per read in `get()`/`warmProxy`.
- Micro-opts: result-copy reuse (C2), units pre-size (C3).
- The CSS runtime functions were brought under the repo's cc ≤ 9 complexity gate.

A pathological gCS-assertion-only microbench (thousands of warm `getComputedStyle` reads and
almost nothing else) still favors the js backend ~5× on the cascade / ~1.4× wall — a known,
non-representative worst case. Migration gotcha: the rust backend canonicalizes computed values
(`font-weight: 700` vs the js backend's `bold`, colors as `rgb(...)`) — adjust `toHaveStyle`
keyword assertions. Making rust the default is deferred until the normal-suite execution gap is
closed and the `toHaveStyle` value-canonicalization change is handled as a migration.

## Rust DOM runtime (rtdom / `turbo-dom` crate)

- **BREAKING: `rtdom::cascade::computed_style[_with_policy]` returns `Rc<HashMap>`** (R1) —
  the getComputedStyle memo hands callers a shared `Rc` instead of cloning the whole map per
  call, taking the hottest path from 6900 → 0 allocs/op (~21× on the rtdom hotspot bench).
  Direct crates.io consumers (turbo-surf) must deref/clone or adopt `Rc`; see the migration
  note. In-repo browser-env is adapted; layout/raster/html2pdf do not call this entry.
- **`getElementsByTagName` version-cache** (R4) — a repeated `getElementsByTagName` against an
  unchanged tree is a cache hit (mirrors the JS `__byTag`): 11,383 → 82 ns/op, 28 → 2
  allocs/op (~139×), the RTL `getByRole`/`getByLabelText` pattern. Public signature unchanged.
- `getElementsByTagName` hotspot added to the rtdom bench harness.

## Chrome 158 browser-env interfaces

New window surface, each verified against a real Chrome 158.0.8127.107 control over CDP (no
inert stubs; the production half stays the embedder's, turbo-surf #556). Combined browser-env
suite: 1078 tests pass.

- **#598** HTML-in-Canvas: `CanvasPaintEvent`, `ElementGeometryUpdateEvent`, `ElementImage`
  (`CanvasDrawElement` is default-on in 158).
- **#599** `TrustedHTMLParserOptions` + `TrustedTypePolicy.prototype.createParserOptions`.
- **#600** `HTMLInstallElement`, `InstallResultEvent`, `oninstallresult`.
- **#597** operation-owned HTML5 drag data store + native CSS `:hover` chain commit.

## Native drag, keyboard and focus host seams (browser-env)

Follow-on host surface for turbo-surf's native input lifecycle, each verified against a real
Chrome 158 control and host-only (never exposed to guest page JS). The combined browser-env
suite (all of the below composed) passes with 0 failures.

- **#601** Every host drag operation call (`set_drag_access`, `disassociate_drag_event`,
  `set_drag_effect_allowed`, `set_drag_drop_effect`, `drag_verdict`, `dispose_drag_operation`)
  now validates a live owning document before any read/mutation — a `with_owned_op` guard that
  rejects foreign/retired/unavailable owners; dispose gains a checked `Foreign` outcome that
  leaves another document's operation intact.
- **#602** `DragEvent` is a branded `class DragEvent extends MouseEvent` over the existing
  mouse-event machinery (instanceof chain + inherited coordinates/buttons/modifiers), with a
  readonly `dataTransfer` that preserves the operation-owned wrapper for a host drag's lifetime.
- **#606** `MouseEvent` `offsetX/Y` and `layerX/Y` derive from the event target's box (via the
  embedder's `getBoundingClientRect` geometry seam) instead of copying client coords, plus
  Chrome's per-member WebIDL `long` conversion; inherited by `PointerEvent`/`WheelEvent`/
  `DragEvent`. Transform/SVG local-point mapping is documented as the embedder's richer seam.
- **#603** `editing_user_input` performs canonical typing/deletion on a focused
  `<input>`/`<textarea>` (cancelable `beforeinput`/`input`, UTF-16 boundaries, live re-resolve
  after `beforeinput`), returning a cancel/stale/mutated outcome.
- **#604** `keyboard_control_selection` applies canonical keyboard caret movement + selection
  extension (Arrow/Home/End, Shift) on a control, scheduling the measured `select`/
  `selectionchange` events; the public `setSelectionRange` path is untouched.
- **#605** `sequential_focus_navigation` computes + commits the next Tab/Shift+Tab focus target
  across shadow roots and frames (tabindex order, disabled/hidden/inert skipping), re-resolving
  the live target after guest callbacks so a stale target is never committed; frame/Page routing
  stays the embedder's.
- **#609** Trusted `MouseEvent` `offsetX/Y` / `layerX/Y` map through a private host-owned
  geometry seam (`mouseEventGeometry`, an engine-namespace hook unreachable by page script)
  instead of the page-replaceable `getBoundingClientRect` / `getComputedStyle` #606 used — so a
  page override can neither alter a trusted event's coordinates nor execute during the read — and
  it resolves transformed / SVG / nested-frame targets the axis-aligned rect could not. A null /
  throwing / foreign seam falls back to Chrome's page-coordinate initializer, never invented
  coordinates; inherited by `PointerEvent` / `WheelEvent` / `DragEvent`.
- **#610** `keyboard_control_selection` adds ArrowUp / ArrowDown vertical caret navigation (+
  Shift extension) with Chrome's sticky preferred-x across repeated moves, plus a rendered-line
  Home/End fix (soft-wrap-aware via a live text-layout seam `registerControlCaretGeometry`,
  keeping the existing no-seam newline behavior for single-line inputs and hard-newline
  textareas); unresolved geometry returns a distinct `UnsupportedGeometry` outcome rather than an
  invented caret.

## Shaping perf (turbo-dom-layout)

- **#607** The shape cache stores `Arc<[ShapedGlyph]>` and returns a refcount bump instead of
  deep-cloning the `Vec` on every hit. Byte-identical output; the clone is 4–9× cheaper (flat,
  O(1) in run length, vs the old O(glyph-count) copy) and a full cache hit roughly halves on
  the hottest text path. End-to-end, an isolated pre/post-#607 A/B (turbo-html2pdf PDF render,
  two addons differing only by the turbo-dom-layout rev, 4 rounds) measured **~5–6% faster on
  prose-heavy workloads** (e.g. legal), tapering on lighter ones — modest and exactly where the
  repeated-shape-hit mechanism predicts.

## Host-internals listener accessor + native-input seams (browser-env)

Surf-routed host-only additions on top of the native-input stack above (turbo-surf #560 / #542 / #568), each verified against the browser-env contracts; never exposed to guest page JS.

- **Listener accessor** — `host_internals::listeners_for(handle)` and `listeners_summary()` return `ListenerInfo { event_type, capture, passive, once, source }` for the live listeners the binding tracks (counts + flags + type strings only; no callback handle / id / node). `ListenerSource::{AddEventListener, Property}` distinguishes a genuine `addEventListener` from a JS property-assigned `on*` handler (`el.onclick = fn`); an attribute-derived `on*` wrapper is excluded (the embedder reads content-attribute handlers statically), so the two sources stay disjoint and are never double-counted.
- **`keyboard_delete_content(control, forward)`** — a canonical Backspace/Delete default: deletes the current selection, or one grapheme at a collapsed caret (UTF-16 / astral correct), firing cancelable `beforeinput` → `input` → `selectionchange` and **never** a `select` event (uses the engine's select-free range primitive). Returns `KeyboardDeleteOutcome { Unreachable, Canceled, Mutated }`.
- **Editing value ranges + select-free typing** — `controlEdit`'s value write now adjusts a control's `createValueRange` OpaqueRanges on typing/insert edits, mirroring the delete/replace seam (typing "XY" over (2,5) of "hello world" keeps a `createValueRange(6,11)` as (5,10)); and its caret restore is select-free, so typing / insert / undo / redo fire `selectionchange` but never `select` (Chrome's behaviour). `execCommand selectAll` still fires `select`.

## npm runtime perf — label index + SoA fragment parse

- **`el.labels` version-cache** — the control→labels association is built once per `Document.__version` (one document-order walk) instead of walked on every `.labels` read. dom-accessibility-api reads `.labels` for every labelable element during `getByRole({name})` / `getByLabelText`, so label-heavy React/RTL suites see a large drop in DOM-walk work. Test-time only — the hot query / parse / match / event paths never touch it.
- **SoA `parseFragmentBuffer` for `innerHTML`** — `innerHTML` / `insertAdjacentHTML` / `ShadowRoot.innerHTML` / `Range.createContextualFragment` parse through the same SoA typed-array buffer `parseBuffer` uses (lazy inflate + per-`(html, context)` memoization) instead of the eager nested parse + marshal. ~2–25× on large fragments; small fragments and the non-crossing `innerHTML=""` fast path are unchanged. React/RTL builds via `createElement`, so this targets innerHTML-heavy / vanilla-DOM tests.

## npm JS runtime fixes (consumer-reported, #611 / #612)

Two bugs reported by a consumer against the RC, both in the npm JS runtime only — no Rust crate
touched (the Rust browser-env already answered `CSS.supports` correctly via its engine grammar):

- **#611** A single `<select>` with no explicitly-selected `<option>` now applies the WHATWG
  selectedness setting algorithm on the option itself: `options[0].selected`, `selectedOptions`,
  `selectedIndex`/`value`, `:checked` and `@testing-library`'s `toHaveValue` all agree. The fix
  flows through the `option.selected` getter (so `:checked` inherits it), memoized per
  `Document.__version` with targeted invalidation at the `selected` setter and form reset;
  `defaultSelected` stays attribute-only.
- **#612** `window.CSS.supports` was `() => true`. It now validates a property/value pair through
  the existing css-shorthand declaration grammar (a positive `valid === true` is required; the
  grammar's pass-through case counts as unsupported) and parses `@supports` condition strings
  (`and`/`or`/`not`, nested parens; `selector()`/functional notation unimplemented → false),
  matching jsdom on the reported cases. Documented limit: a real property the engine lacks a
  strict value grammar for returns false (required to reject unknown properties and
  `-webkit-touch-callout`).

## Fixes

- browser-env cascade callers adapted to R1's `Rc<HashMap>` return (`view_transitions`,
  `selection`) — this break was latent until the combined browser-env build, since R1 was
  originally validated only against the `turbo-dom` crate, not its downstream consumers.

## Release validation (pending)

Run the documented gates on the release head (`scripts/check-versions.py`,
`npm run check:css:host`, `test:cov`, `test:vitest`, `test:jest`, `conformance`) plus the full
CI matrix, then validate the RC in turbo-surf, turbo-test and turbo-html2pdf before creating
the release PR / tag. Do not tag or publish without the owner's explicit authorization.

Note: after the #601–#610 work, the RC advanced with the surf-routed browser-env host seams
(listener accessor #560, `keyboard_delete_content` #542, property-source, and the editing
value-range + select-free-typing fixes #568), the two npm perf features (label index, SoA
`parseFragmentBuffer`) and the #611 / #612 npm fixes — so the consumers are re-validated against
the current release head (the editing/select fixes change browser-env, which the Rust consumers
build). turbo-surf, turbo-test and turbo-html2pdf are repinned to the final tip and running
their full suites (turbo-test also runs its five app-validation targets — website-global,
standalone-chat-app, payroll-app, ui-design-components and flux-apis/Jest). Before the final
tag, the consumer repins must drop their temporary `[patch.crates-io]` to the local worktree and
point at the published 0.8.9 crates (the release-guard rejects `[patch]`).
