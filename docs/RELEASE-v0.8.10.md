# v0.8.10 release notes

Release date: **2026-12-09**. All DOM-family crates and the npm package move to **0.8.10**;
`turbo-dom-v8` stays at 158.0.0, `turbo-dom-tiny-skia` at 0.11.4 and
`turbo-dom-rav1d` at 1.1.0 (independently pinned). Package and registry availability
are established by the gated tag-publishing workflow.

Consumer-facing changes and required adaptations are in
[docs/MIGRATION-v0.8.10.md](MIGRATION-v0.8.10.md). This release is additive and
mostly conformance work; the browser-env Chrome-158 surface add-on is opt-in and
the default prototype-order profile remains Chrome 156. Shared conformance fixes
apply with or without the add-on.

## Crate release map

| Crate | Version | Release scope and history |
|---|---|---|
| turbo-dom | 0.8.10 | Parser/DOM hardening, caches and widened SoA attribute counts; [crate history](../crates/turbo-dom/CHANGELOG.md) |
| turbo-dom-layout | 0.8.10 | Per-run space-advance memoization and family alignment; [crate history](../crates/turbo-dom-layout/CHANGELOG.md) |
| turbo-dom-raster | 0.8.10 | Family dependency alignment; retained/region APIs came in earlier releases; [crate history](../crates/turbo-dom-raster/CHANGELOG.md) |
| turbo-dom-browser-env | 0.8.10 | Browser contracts, local geometry and lifecycle fixes; [crate history](../crates/turbo-dom-browser-env/CHANGELOG.md) |

The root `turbo-dom-parser` is npm-only (`publish = false`). The separately
published V8/tiny-skia/rav1d derivatives keep their own versions. Each crate
README includes current capabilities, host responsibilities and older upgrade
notes; the historical backfill does not attribute all those features to 0.8.10.

## Chrome 158 surface add-on (#618)

A gated, opt-in profile that exposes the DOM and canvas members that are new in
Chrome 158 on `Element`, `ShadowRoot` and `HTMLCanvasElement`. It is installed
explicitly with `install_chrome158_surface` (an embedder opt-in; turbo-dom-only
realms supply the ambient `WritableStream` / `DOMMatrix` the add-on's members
use). The new members are ordered by a per-context **key-order profile overlay**
(`key_order.rs`) layered over the base Chrome-156 own-key table, so a realm can
re-order the three core prototypes it extends without disturbing the default
build's Chrome-156 order. Every member's shape and behavior is pinned
member-for-member to a committed real-Chrome control
(`chrome158_surface_chrome158.json`, Chrome 158.0.8127.108), reproducible by the
saved probe collector for future Chrome versions.

The default build does not install the add-on and retains the Chrome 156 key-order
profile. It still receives the standard-interface and behavior fixes below.

## Browser parity backfill and deep review

The [audit record](PARITY-AUDIT-v0.8.10.md) maps the turbo-surf v0.8.9 inventory
to current DOM fixes, paired Chrome controls and embedder-owned residuals.
Incremental HTML preserves live identities, template ownership and custom-element
construction timing. URLSearchParams conversion, observer thresholds and genuine
TextEncoder destination brands match the saved Chrome 158 regressions.

## Nested Window parity and tables

The [reusable Window crawl](WINDOW-CRAWL.md) checks nested metadata and prototype
graphs. Its TDD fixes add the CharacterData HTML family, correct native method
shape and CDATA/SVG inheritance, and supply live table rows/cells, section
creation/replacement, row/cell insertion/deletion and bounded attribute reflection.

## Local SVG geometry and nested contracts

SVG path, rect, circle, ellipse, line, polyline and polygon now supply real length,
point, bounds and fill/stroke queries (#647). SVGPoint/SVGRect values keep private
state and enforce receiver brands. The [geometry contract](SVG-GEOMETRY.md) lists
input budgets, coordinate scope and residual text/group/transform work (#650).
This is native browser-env work; the npm JS runtime retains its own geometry path.

CSS rule setters forward assignments without premature conversion, nested styles
keep private state, and CSSStyleRule.cssRules is readonly. UIEvent and
InstallResultEvent inherit Event constants; `new reportError()` throws (#649).

## Browser-env standard interfaces

The V8 browser environment gains the following standard interfaces (present in
real browsers since Chrome 156), each verified against a committed real-Chrome
158 control:

- Tree traversal: `NodeIterator`, `TreeWalker`, `NodeFilter` (WHATWG traversal
  algorithms, the active-flag recursion guard, `whatToShow` filtering, filter
  return coercion, and the pre-removing liveness adjustment).
- Observers: `ResizeObserver` and `IntersectionObserver` (interface shape,
  constructor validation and option read order, `rootMargin` / `scrollMargin`
  parsing, threshold conversion/range, `trackVisibility` gating; fire-once
  delivery is turbo-dom's documented no-layout contract).
- Platform globals: `URL` / `URLSearchParams` (backed by rust-url) and
  `TextEncoder` / `TextDecoder` (a real UTF-8 codec with streaming, fatal mode,
  BOM handling and `encodeInto`).
- Canvas objects: `Path2D`, `CanvasGradient`, `CanvasPattern` (construction,
  the path op log, color-stop and geometry validation).
- Per-element SVG interfaces (`SVGPathElement`, `SVGGElement`, the gradient and
  text intermediates, …) with Chrome's identity — `constructor.name`,
  `@@toStringTag`, the prototype chain, the `instanceof` matrix and the Web IDL
  static constants — plus local geometry for the seven basic SVG shape types.
- CSS at-rule interfaces (`CSSMediaRule`, `CSSSupportsRule`, `CSSPageRule`,
  `CSSKeyframesRule`, `CSSKeyframeRule`, …).
- `VisualViewport`, `HTMLModElement` (`<ins>` / `<del>`), and the `<frame>` /
  `<frameset>` → `HTMLFrameElement` / `HTMLFrameSetElement` mapping fix.

## Mutation and ownership stability

Idempotent CSS property writes no longer rewrite inline style or queue false
attribute records (#653), matching Chrome in a bounded autosize-style observer
regression.
Value equality retains float precision and pending shorthand state; cssText and
direct setAttribute keep their explicit mutation behavior. Collected wrapper
lookups and sparse ownership maps are pruned after GC (#651), while held nodes
retain their ancestors, siblings and expandos.

## Parser hardening

- `deep_clone` (the `<selectedcontent>` option-content clone) and the node
  `count` walk are iterative, so deeply nested parsed input — a `<template>`
  inside a `<selectedcontent>`'d option, or `parseRaw` of deeply nested markup —
  no longer overflows the stack.
- The SoA attribute count widened `u16` → `u32`, so a tag carrying more than
  65535 attributes no longer wraps. The napi `parseBuffer` layout and the JS
  runtime's buffer reader move in lockstep (38 bytes/node).

## rtdom performance

- `getComputedStyle` returns a shared `Rc<HashMap>` on the no-shadow path
  (borrowed matched rules, no per-rule clone).
- `getElementById` uses a version-cached bare-id map; the sibling walk,
  `is_html` and `create_element` hot paths are allocation-free (the churn and
  sibling-rank allocation gates are unchanged).

## Conformance, matched to Chrome 158

Fixes found and validated across four rounds of adversarial review, each checked
against a real Chrome 158 control before landing:

- `customElements.define`: the full PCENChar name grammar (an invalid name →
  `SyntaxError`), a duplicate name or a reused constructor →
  `NotSupportedError`, and a non-constructor (arrow / async / generator /
  bound-without-prototype) → `TypeError`, with Chrome's messages.
- `hsl()` saturation / lightness clamped to `[0%, 100%]`.
- `:required` / `:optional` element applicability.
- Event dispatch: object listeners run with `this` = the listener object, and a
  listener removed mid-dispatch is skipped.
- SVG Web IDL static constants live on the interface object as well as the
  prototype.
- IntersectionObserver constructor validation order, dictionary-member read
  order, and the `observe()` Element / receiver checks.
- `TextDecoder.decode()` on a detached buffer returns `""`.
- `window.location` port normalization (default-port drop, leading-zero strip)
  and scheme lowercasing.
- The CSSOM comment-stripper no longer corrupts multi-byte UTF-8.

## Gates

The branch is held to the usual gates: 100% rtdom and parser-`core.rs` line
coverage, the browser-env 97.6% floor, the npm coverage floors (lines/functions
100, branches ≥ 97.3) and conformance, the `cc ≤ 9` complexity gates, the
`clippy::pedantic` lint on the base / layout / raster crates, the churn and
sibling-rank allocation gates, and `check-versions.py`. Changed production
branches have behavior assertions, paired Chrome controls where applicable and
explicit host/fault-injection controls for internal lifecycle guards.

## Validation and larger remaining gaps

At `af5fa7bd`, the whole-PR changed-production-branch gate passed **1,843/1,843 (100%)** against
`39ff39345642ea84a18ca764f006aa78427f073b`; see the
[whole-PR receipt](evidence/v0.8.10-whole-pr-branches.json). Earlier receipts use
the narrower backfill base. Local checks use the same guard and complexity
commands with their original limits. Full remote CI at the prepared release head
must pass before merge/tag/publication. PR #652 is ready for review; a new
documentation push starts fresh PR checks and does not inherit an older head's
green status. Full manual CI on `a14770fc16a77b8bdc9931639e66379479e4fd39`
passed in [run 48381395760](https://github.com/miaskiewicz/turbo-dom/actions/runs/48381395760),
including macOS after capacity-only retries. This result excludes the separate
mutation-sweep workflow. The later exact-head PR CI and separate full mutation
sweep on `a6f26407` both passed:
[CI 48410014401](https://github.com/miaskiewicz/turbo-dom/actions/runs/48410014401),
[mutation sweep 48410014565](https://github.com/miaskiewicz/turbo-dom/actions/runs/48410014565).
The owner lifted the performance hold and authorized merge/tag/publication;
subsequent commits still require their own passing PR checks.

All five original turbo-test workloads pass after repinning to runtime
`62e5ae8171ee1f5ce785bd2d2e4b61ff50947ef3` with the reviewed runner adapter:
92,050 passed, zero failed, six existing skips. Website inputs changed during
the study, so both versions were checked against one immutable current-source
copy. Older `811f2d01` measurements retain their original inputs and source.
These are correctness results, not a performance claim. The key-order and
computed-cascade work reductions are included in this fresh consumer validation.
Their [focused changed-line/branch receipt](evidence/v0.8.10-perf-work-reduction.json)
is separate from the older whole-PR result; no whole-suite speedup is claimed.

Numeric no-layout client/scroll metrics and paced fallback frames (#654), plus
traversal callback contracts (#655), address the recorded payroll stall and the
new Chrome-backed regressions. Real connected-page geometry remains host-owned.
Larger observer saturation, counter-descriptor and image-source brand gaps are
tracked under v0.9.0 [#656](https://github.com/miaskiewicz/turbo-dom/issues/656).
Path2D constructor branding/coercion remains tracked under v0.9.0
[#658](https://github.com/miaskiewicz/turbo-dom/issues/658). Exact known-gap
assertions do not count as parity with Chrome.
