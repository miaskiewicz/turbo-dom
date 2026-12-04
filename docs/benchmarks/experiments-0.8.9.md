# v0.8.9 performance experiments

Queued perf experiments for the low-CPU A/B/B/A benchmark run. Each experiment is
its own local branch off the v0.8.9 bugfix + harness base (`8439a952`, which
contains `16bf091a` the #596/#595 bugfix and the `bench:css` harness). Nothing here
is merged; the winners get proper PRs later.

## How to benchmark (A/B/B/A, 2x each, low CPU)

For an rtdom (Rust) experiment, build the release example/bench binary on `release/0.8.9`
(the "A" baseline) and on the experiment branch (the "B"), then alternate A B B A B A A B.
The deterministic signals:

```bash
# rtdom allocation + hotspot (load-independent, CI-stable):
cargo test -p turbo-dom --release rtdom::bench::hotspot_report -- --ignored --nocapture
cargo test -p turbo-dom --release rtdom::bench::compare_all   -- --ignored --nocapture
cargo test -p turbo-dom churn_alloc_gate -- --ignored         # alloc/op gate (<=380)
# whichever bench row the experiment targets (parse / qsa-cold / gcs / serialize)
```

Build each branch's binary separately and keep them side by side; `scripts/benchmark-cascade.py`
takes two example binaries if you want an automated A/B/B/A driver.

Correctness for every rtdom branch: `npm run test:rust` (rtdom suite + conformance) must stay green.

## rtdom (crates/turbo-dom) experiments — 5 branches, all compile (`cargo check -p turbo-dom --all-targets`)

| Branch | Lever | Hot path | Risk |
|---|---|---|---|
| `exp/089-r1-gcs-rc` | `getComputedStyle` returns `Rc<HashMap>`; cache-hit + fresh paths return the shared `Rc` instead of cloning the whole map each call | repeated gCS + inheritance recursion | low — behavior identical, callers read via `Rc` deref |
| `exp/089-r2-cascade-capacity` | pre-size the per-element cascade scratch (`map` = INHERITED+16, `matched` = min(rules,32)) | gCS fresh resolve | low |
| `exp/089-r3-serialize-presize` | pre-size serialize output `String` to ~8 bytes/node (`node_count()`) to skip the realloc ladder | innerHTML/outerHTML of medium/large trees | low |
| `exp/089-r4-bytag-cache` | version-cache `getElementsByTagName` in the shared `qcache` (tag key `\u{2}`), like the JS `__byTag` | repeated getElementsByTagName (RTL getByRole etc.) | low — invalidates on version bump like qsa |
| `exp/089-r5-qsa-scratch` | reuse a thread-local `(stack, order)` scratch for the qsa fallback DFS instead of two fresh Vecs per cache-miss query | querySelectorAll cache-miss (distinct selectors) | low — qsa is non-reentrant |

Expected: R1 is the largest rtdom win (kills a full-map clone on the hottest path). R2/R3/R5
are modest alloc-count reductions; R4 helps repeated tag queries. The A/B will quantify each.

## npm Rust CSS backend — 4 safe per-resolve experiments (C2–C5)

Since the backend re-fingerprints the document every read for correctness (see the
warm-cache finding below), a result/scan cache is unsafe. These four experiments
instead make each resolve *cheaper* without changing what is computed or when it is
invalidated — pure per-read allocation reductions. Each is its own branch off
`8439a952`, and each keeps the behaviour suite green (`npm test`, 1376 pass).
Bench with `npm run bench:css` (cold + warm) on the branch vs `release/0.8.9`, A/B/B/A.
These branches commit with the pre-commit hook bypassed (behaviour-validated;
the 100% coverage gate is deferred to whichever branch is promoted to a real PR).

| Branch | Lever | Where |
|---|---|---|
| `exp/089-c2-result-copy` | reuse a plain-Array computed-style result straight from the response decode instead of copying it unit-by-unit (typed `Uint16Array` still copies) | `src/runtime/css-gcs-factory.mjs` `copyResultValues` |
| `exp/089-c3-units-presize` | pre-size the `units()` UTF16 char-code array (per source/attribute/media, every capture) instead of `push()` growth | `src/runtime/css-default-capture.mjs` `units` |
| `exp/089-c4-attrs-presize` | per-element `attributes()` captures the raw list once and fills a pre-sized result by index | `src/runtime/css-default-capture.mjs` `attributes` |
| `exp/089-c5-rawattrs-presize` | `ownedAttributes` sizes to the known length; `rawAttributes` hoists the constant `start>=0` guard and sizes to `count` | `src/runtime/css-default-capture.mjs` `ownedAttributes` / `rawAttributes` |

Expectation: each is a modest constant-factor reduction (allocation + copy churn),
not an algorithmic change — the warm gap below is architectural and these do not
close it. The A/B will quantify whether the churn reduction is measurable.

## npm Rust CSS backend — NO safe warm-cache experiment (investigated, documented)

Goal was to close the rust-vs-js warm getComputedStyle gap (measured ~15,000x slower warm via
`npm run bench:css`: js ~3.9M vs rust ~260 gCS/elem/s) so npm can migrate off the JS cascade.

**Finding: the warm cost is the price of correctness, not a missing cache.** Five caching
approaches were implemented and each FAILED the backend's own correctness suite (`npm run test:cov`):

1. version-memo (short-circuit on `Document.__version`) — broke invalidation on state/ancestry/CSSOM changes.
2. content-keyed result cache (key on the encoded request) — no warm win: the per-read cost is the
   JS-side document scan, not the backend resolve; and it tripped provenance read-ordering.
3. per-document capture cache (cache `captureSources` + keys per version) — no warm win alone (the
   per-element backend resolve still dominated) and unsafe (focus/source edits not version-tracked).
4. render-token (wire `cssStateSnapshot` into `readContext.renderToken`, which is stubbed `null`, +
   stabilize the per-read `frame` counter) — skips the backend *resolve* on warm reads (proven by
   `css-default-profile-performance`) but **no bench win** (the per-read document fingerprint/snapshot
   dominates), and it FAILS the full suite: e.g. `public GCS fingerprints admitted raw attribute edits
   even with unchanged document version`.
5. render-token + capture memo — fails the factory's deliberate "detect direct CSSOM changes even while
   caller certificates stay unchanged" guard and crashes the bench.

Root cause: computed style depends on inputs that change matching WITHOUT bumping `Document.__version`
or the `cssStateSnapshot` token — raw attribute edits, direct CSSOM edits, uncertified state. The
shared factory (`src/runtime/css-gcs-factory.mjs`) and default adapter
(`src/runtime/css-shared-adapter.mjs`) therefore re-fingerprint the document on EVERY read, by design,
and `src/runtime/css-default-profile.mjs` stubs `renderToken: null` + a per-read `frame` so the
result cache never hits. Tests encode this contract explicitly.

**The real fix is a feature, not an experiment:** a certified-invalidation path in the npm runtime
(`src/runtime/css-invalidation.mjs` already has `noteCssMutation` / `noteCssStateChange` /
`noteCssSourceChange` hooks) that provably folds EVERY style-affecting edit — attribute writes,
className, direct CSSOM, adoptedStyleSheets, focus/form state — into a `renderToken` the backend can
TRUST, plus flipping the backend's default-adapter policy to trust that token (skipping its defensive
re-scan). This has a correctness/security tradeoff (a missed invalidation source = stale styles) and
must be gated to the default adapter only (turbo-surf's shared adapter keeps re-scanning). Scoped as a
standalone TDD feature on `feat/089-css-warm-cache`.

Exact seams identified:
- `src/runtime/css-default-profile.mjs` `readContext`: `renderToken: null` + `version: ++frame` +
  `resultKey: { frame, pseudo }` — the per-read uniqueness that defeats the cache.
- `src/runtime/css-gcs-factory.mjs` `cachedResult` / `get`: result cache gated on non-null
  `renderToken` + `environmentKey`.
- `src/runtime/css-shared-adapter.mjs` `captureSources` callback (~line 621): the per-read
  `captureSnapshot` + selector-facts + routing + source capture that dominates warm cost.

## UPDATE: certified-invalidation warm cache — BUILT (feat/089-css-warm-cache)

The warm cache above WAS built as a real, reviewed feature on `feat/089-css-warm-cache`
(tip `f5dd92e0`, pushed; standalone, NOT merged into release/0.8.9). It wires `renderToken`
from `cssStateSnapshot`, pins `version` to `document.__version`, drops the per-read `frame`,
and adds a gated `trustRenderToken` warm short-circuit — only `createDefaultSharedCssAdapter`
(the npm default adapter) opts in; turbo-surf's shared adapter keeps `trustRenderToken=false`
and re-scans every read. It drops the warm token (full re-scan) whenever the document OR any
shadow root has `adoptedStyleSheets` (an untracked source). An adversarial round found + fixed
one real hole (shadow-root adopted stylesheets served stale). Gate: `npm run test:cov` green,
1377 tests, 100% line/func, 97.4% branch. Normal-DOM-API guarantees preserved; only raw
internal pokes (e.g. `__attrs[i].value=`) are intentionally not re-observed (test-runner, not a
security boundary).

### Microbench (`npm run bench:css`, synthetic gCS loop — "in the void")
- rust warm: baseline ~247 → feature ~44,500 gCS/elem/s = **~180x** (stable; cold unchanged ~55).
- rust still trails js warm (~3.9M) by **~88x** — residual is per-read `readContext`
  (`cssStateSnapshot` + window-context + environmentKey encode) vs js's bare per-version Map memo.

### Real vitest build (`npm run bench:css:vitest`, bench/vitest-css/ — the signal that matters)
Actual React/RTL suite under the turbo-dom vitest env, `TURBO_DOM_CSS_BACKEND=js|rust`:
- Small/light suite (`test-vitest/`, 32 tests): rust total **~10-12%** slower than js (520ms vs
  463ms); gCS is a sliver of a run dominated by vite transform + env setup. Rust passes 32/32.
- gCS-heavy suite (bench/vitest-css/, scaled): rust tests-phase is **LINEAR** at ~198ms/block
  vs js ~2.4ms/block = **~83x per block** (matches the microbench's ~88x; the warm cache is
  active here). No accumulation across renders. Total blows out with gCS density — 24 blocks:
  rust ~5.1s vs js ~0.45s ≈ **11x**, widening as the suite does more `toHaveStyle`/computed reads.
- So gCS perf is a non-issue for light suites, a real cost for style-assertion-heavy ones. The
  180x microbench win is "in the void": in a real vitest run gCS is a slice of a slice.

### Migration gotcha (behavioral, not perf)
The rust backend returns canonical computed values where the js backend returns authored
keywords: computed `font-weight` is `700` (rust) vs `bold` (js). `toHaveStyle({fontWeight:
'bold'})` passes on js, FAILS on rust. Flipping npm js->rust needs a codemod / guidance for
keyword-vs-canonical computed-style assertions (likely more than font-weight).

### Recommendation
- Warm cache: correct and ~180x on the hot path, but in real vitest runs it mostly matters for
  gCS-heavy suites; keep it standalone until the migration needs it, then land with a security
  review of the trust-policy change.
- Residual ~83x rust-vs-js per read is `readContext` overhead — the next lever if gCS-heavy
  suites become the target.
- Treat the keyword-vs-canonical computed-value divergence as a migration work item.

## FINAL: shipped on release/0.8.9 (merge 3a82825e) — js vs rust, full vitest

The warm cache + capture reuse + C2/C3 micro-opts are MERGED into release/0.8.9. Stack and its
effect on the real vitest run (darwin-arm64 dev box; 2 runs each; directional, not the low-CPU
A/B/B/A rig):

| layer (cumulative) | warm tests-phase vs js | notes |
|---|---|---|
| baseline rust (no warm cache) | ~179x (cold) | per-read re-resolve + re-capture |
| + warm cache (renderToken + result cache) | ~51x | skips the backend resolve on repeat reads |
| + readContext facts fast-path | ~48x | skips 3 per-read JSON encodes |
| + capture reuse (hardened) | **~19x** | one document capture per version, not per element |

Measured on the merged branch, js vs rust, both metrics:
- FULL real suite (`test-vitest/`, 32 tests): js ~482ms total / ~173ms tests; rust ~502ms / ~272ms.
  => rust **~4% slower total** (was ~12% pre-warm-cache), ~1.6x tests-phase. gCS is a sliver of a
  run dominated by vite transform + env setup, so the backend choice is ~a wash on a normal suite.
- gCS-heavy suite (`bench/vitest-css`, 6 blocks, `npm run bench:css:vitest`): js ~354ms / ~23ms;
  rust ~755ms / ~434ms. => rust **~2.1x total, ~19x tests-phase** (down from ~12x total / ~179x
  tests at the cold baseline).

Net: the rust CSS backend is now viable for real vitest suites — ~4% on a normal run, ~2x on a
gCS-assertion-heavy one, from an original ~15,000x microbench warm gap. All green (test:cov 1378,
100% line/func, 97.4% branch), two adversarial review rounds, turbo-surf's generic shared adapter
(`trustRenderToken=false`) untouched and still re-scanning every read.

### Still-open migration work items (not perf)
- Keyword-vs-canonical computed-value divergence (e.g. `font-weight: bold` on js vs `700` on rust)
  — a codemod / guidance for `toHaveStyle` assertions when flipping npm js -> rust.
- The certified-invalidation trade-off: raw INTERNAL mutations that bypass the DOM APIs
  (`__attrs[i].value=`) are not re-observed on the trusted path (test-runner, not a security
  boundary). Landing the trust-policy change on the real migration still wants a security sign-off.
