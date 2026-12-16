# Migrating to turbo-dom v0.8.9

What a consumer (turbo-surf, turbo-test, turbo-html2pdf) must know to validate against
the v0.8.9 release candidate. Scope: changes on `release/0.8.9` relative to v0.8.8.
Most of v0.8.9 is internal performance work (no action); the one item that needs code
adaptation is the Rust cascade return type.

## BREAKING — Rust crate API (action required for direct rtdom consumers)

**`turbo-dom` (crates.io): `rtdom::cascade::computed_style` and
`computed_style_with_policy` now return `Rc<HashMap<String, String>>` (was
`HashMap<String, String>`).** Commit `fd816602` ("perf(rtdom): getComputedStyle returns
Rc<HashMap>") — the getComputedStyle memo hands callers a shared `Rc` instead of cloning
the whole resolved map per call (hottest path 6900 → 0 allocs/op, ~21× on the rtdom
hotspot bench).

Adapt callers:
- Read-only callers that pass the result as `&HashMap` or read via `.get(...)` need **no
  change** — `&Rc<HashMap>` deref-coerces to `&HashMap`, and `.get`/`&*`/iteration work
  through `Rc`'s `Deref`.
- Callers that **store or return it as an owned `HashMap`** must either change the local
  type to `Rc<HashMap<String, String>>` (preferred — keeps the alloc-free win) or deref +
  clone where an owned map is genuinely required: `(*computed_style_with_policy(..)).clone()`.

Who this affects:
- **turbo-surf** — consumes `rtdom::cascade` directly; apply the adaptation above.
- **turbo-test** — consumes this only through `turbo-dom-browser-env`, which is **already
  adapted in-repo** (commit `76877e4b`, `view_transitions.rs` / `selection.rs`); no action.
- **turbo-html2pdf** / `turbo-dom-layout` / `turbo-dom-raster` — do **not** call this
  cascade entry (verified: no references to `computed_style`/`computed_style_with_policy`
  in those crates' `src/`). Unaffected.

Rollback: none needed at the consumer; the change is source-level and compile-checked. If a
consumer cannot adapt in time, pin to v0.8.8 for that crate.

## ADDITIVE — new browser-env surface (no action; now available)

Chrome 158 DOM interfaces exposed on the window by `turbo-dom-browser-env`, each verified
against a real Chrome 158.0.8127.107 control and gated to real behavior (no inert stubs):
- #598 (`68d6a61e`): `CanvasPaintEvent`, `ElementGeometryUpdateEvent`, `ElementImage`
  (HTML-in-Canvas; `CanvasDrawElement` is default-on in 158).
- #599 (`76015da9`): `TrustedHTMLParserOptions` + `TrustedTypePolicy.prototype.createParserOptions`.
- #600 (`e0a9991a`): `HTMLInstallElement`, `InstallResultEvent`, `oninstallresult`.

The DOM/event surface lives in browser-env; the production half (canvas paint events from a
real paint; the install service / `navigator.install`) remains the embedder's concern
(turbo-surf #556). Combined browser-env suite: 1078 tests pass.

## Performance — npm JS runtime (no API change)

The rust CSS backend (`cssBackend: 'rust'`) was sped up substantially (it was ~+14% wall /
+18% cpu slower than js at v0.8.8) via the batch resolve-all-per-version + warm cache +
trust-gated lazy decode + the E7 per-element signature memo + the E8 result-key memo — all
internal, changing no public runtime surface. It is **not at parity** on a normal vitest suite:
total wall is roughly a wash (~3–5%, dominated by vite transform/env) but the DOM/CSS execution
is still ~1.7× the js backend, so **`cssBackend` stays `'js'` by default** and rust is opt-in.
On a pathological gCS-assertion-only microbench the rust backend is ~5× the js cascade / ~1.4×
wall (a known, non-representative worst case — see the [historical experiment archive](RETIRED-NOTES.md)).

**`toHaveStyle` gotcha when flipping a suite from the js to the rust CSS backend:** computed
values come back canonicalized by the rust backend (e.g. `font-weight: 700` vs the js
backend's `bold`, colors as `rgb(...)`). Update keyword-vs-canonical assertions accordingly.

## Not in this note

Unmerged experiment branches (`exp/089-*`: g2-codec, e1-structural-memo, the per-record
r-branches) are measured/drafted work, not part of the release candidate.
