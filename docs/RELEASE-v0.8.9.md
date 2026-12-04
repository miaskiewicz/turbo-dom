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
on a real vitest suite. 0.8.9 closes most of that: on a normal vitest suite (test-vitest, 32
tests) **total wall is now roughly a wash** (rust ~525ms vs js ~507ms, ~3–5%, dominated by
vite transform + env setup, which are backend-independent). But the **DOM/CSS execution
(tests-phase) is still ~1.7× the js backend** (rust ~311ms vs js ~180ms), so rust is **not at
parity** on a normal suite and **`cssBackend` stays `'js'` by default** — rust remains opt-in.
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

## Fixes

- browser-env cascade callers adapted to R1's `Rc<HashMap>` return (`view_transitions`,
  `selection`) — this break was latent until the combined browser-env build, since R1 was
  originally validated only against the `turbo-dom` crate, not its downstream consumers.

## Release validation (pending)

Run the documented gates on the release head (`scripts/check-versions.py`,
`npm run check:css:host`, `test:cov`, `test:vitest`, `test:jest`, `conformance`) plus the full
CI matrix, then validate the RC in turbo-surf, turbo-test and turbo-html2pdf before creating
the release PR / tag. Do not tag or publish without the owner's explicit authorization.
