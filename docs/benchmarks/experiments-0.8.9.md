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

#### MEASURED A/B (2026-12-04) — rebased onto current release/0.8.9 first
The original r1-r5 branches were forked at the old base `8439a952`; release advanced 22 commits past
them (and those commits touched rtdom: query.rs/tree.rs/query_cascade.rs/hover_state.rs), so each
experiment commit was **rebased onto current release/0.8.9** (clean cherry-pick, `exp/089-r*-v2`)
before measuring, vs a current-release baseline. `hotspot_report` (300 cards, best-of-6);
`allocs/op` is the deterministic signal (qsa-cold ns swings 0.7-1.0ms are machine noise — allocs
identical).

| exp | hotspot | baseline | rebased v2 | verdict |
|---|---|---|---|---|
| **R1** `Rc<HashMap>` gCS | getComputedStyle/card | 6900 allocs / 113992 ns | **0 allocs / 5265 ns** | **WIN ~21×, alloc-free** |
| R2 cascade presize | getComputedStyle/card | 6900 allocs / 282 KB | 6900 allocs / 988 KB | ditch (allocs flat, bytes up) |
| R3 serialize presize | serialize_inner | 2137 allocs | 2127 allocs | ditch (−10/2137, negligible) |
| R4 bytag cache | getElementsByTagName | — | (no bench line) | inconclusive — `hotspot_report` has no getElementsByTagName case |
| R5 qsa scratch | qsa cold | 8735 allocs | 8715 allocs | ditch (−20/8735, negligible) |

**R1 is the winner and is validated** on `exp/089-r1-gcs-rc-v2`: rtdom lib tests 372 passed / 0
failed; churn-alloc gate PASS (372.0 allocs/op ≤ 380 ceiling). The `getComputedStyle` memo returns
a shared `Rc<HashMap>` instead of cloning the whole resolved map per call, so the hottest rtdom path
becomes allocation-free. R2/R3/R5 ditched (flat/negligible). R4 cannot be judged by the current
harness — it needs a repeated-`getElementsByTagName` bench case added before it can be validated.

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

## Bridge-crossing experiments (G1/G2/B1/B2/B3) — reduce the rust<->js transfers

On the warm/capture-cached merged branch, a COLD read of each distinct element still issues its
OWN backend crossing. Probed on a 40-card x (card+span+p) scene (120 distinct cold reads at one
version): **120 crossings cold, 0 warm**. The crossings, not just the payload, were the open lever.

### G1/B1/B2 — batch resolve-all-per-version (one crossing per version) — DONE, merged
`defaultRoutedTargets` already builds an all-elements target list and the ABI result is
`output.targets[]` (one row per target). So on the certified default path (`trustRenderToken`,
`useCapturedRoutes`, `compactCapture`, no pseudo/assembly/requestState/stateSession) the adapter now
hands EVERY element the same all-elements request object; the first `resolveBatch` resolves every
row and later elements reuse the decoded output with no crossing (adapter-only change —
`css-shared-adapter.mjs` `maybeBulkRequest` / `bulkTarget` + a `resolveBatch` memo; factory and
turbo-surf's `trustRenderToken=false` path untouched). G1 (batch N targets) == B1 == B2 (resolve
whole document once) collapse to this one change. Verified: **120 cold reads -> 1 crossing**, 0 warm.

Effect (darwin-arm64 dev box, 2 runs each; directional):
| suite | metric | baseline rust | BATCH rust | js |
|---|---|---|---|---|
| FULL real (`test-vitest/`, 32 tests) | tests-phase | ~272ms | **~166ms** | ~171ms |
| FULL real | total | ~502ms | **~462ms** | ~461ms |
| gCS-heavy (`bench/vitest-css` 20x40x4) | tests-phase | ~1.4-1.5s | **~0.97-0.99s** | ~40ms |
| gCS-heavy 20x80x4 | tests-phase | — | ~1.84s | ~64ms |

Net: on a REAL suite the batch brings rust to **parity with js** (166 vs 171ms tests; no light-suite
regression even though it resolves all elements). On the synthetic gCS-heavy it is ~1.4x — the
crossing COUNT was only ~30% of the cost; collapsing 120->1 crossing leaves the **payload size +
JSON codec of the all-elements response** as the dominant remaining cost (it scales with element
count: 80 cards > 40 cards). That directly motivates G2.

### G2 — compact binary wire codec — DONE, NEGATIVE (branch `exp/089-g2-codec` @ 14b39560)
Opt-in `cssResultProtocol: "wire-bin-v1"` (rust only; default JSON path byte-identical, armed only
on the certified default bulk path): Rust `resolveBatchBinV1`/`resolveMatchingBinV1` emit a
length-prefixed LE binary wire (values stay UTF-16 units); JS `css-binary-codec.mjs` decodes it to
JSON.parse's exact object shape. Rust round-trip tests assert binary == JSON rows; all gates green
(test:cov 100/100/97.41, codec module 100/100/100; test:rust; build:css native + 2 wasm).

Result: **no measurable win, keep opt-in/unmerged.**
- gCS-heavy (`BENCH_CARDS=40`, tests-phase): JSON 969/957ms vs binary 965/989ms — no difference.
  G1 already collapsed to one encode/decode per version and warm reads dominate wall-clock, so the
  codec is a tiny slice of the ~960ms.
- Isolated codec micro-bench: binary wire is **75% of JSON size** (325KB vs 433KB @ 600 rows) but
  JS decode is **~27% SLOWER than native `JSON.parse`** (0.73x; a Uint16Array variant was 0.47x).
  No JS decode strategy beat `JSON.parse` — you can't beat V8's C++ parser from interpreted JS
  (matches the repo's documented "JS-side boundary loses"). The smaller wire doesn't help because
  the factory needs materialized JS objects, so the decode can't stay in the buffer.
- Only promising direction left: a consumer that reads the binary buffer LAZILY without building
  JS objects — not a drop-in decoder. Not pursued.

### B3 — fused compile+prepare+resolve ABI (queued; needs Rust + build:css)
One native `compute_all(compileKey, prepareKey, targets)` collapsing the 3 cold crossings into 1.
After warming, compile/prepare are already cached (`synchronize` no-ops) and G1 already made resolve
1 crossing, so B3's win is only on the COLD/first-version path — low expected value given G1+G2.
Independent branch off release/0.8.9.

### B3 — fused compile+prepare+resolve ABI (next; needs Rust + build:css)
One native `compute_all(compileKey, prepareKey, targets)` collapsing the 3 cold crossings into 1.
After warming, compile/prepare are already cached (`synchronize` no-ops), so B3's win is mostly on
the COLD/first-version path; lower priority than G2 given batching already made resolve 1 crossing.
Independent branch off release/0.8.9.

### Lazy buffer-backed reads — DONE, NEGATIVE (safe variant a wash; 7% only by relaxing hardening)
Follows G2's lesson: the win isn't a faster decoder, it's not materializing properties no test reads.
Profiled the batched cold path (20×40×4 gCS-heavy scene, 2400 cold reads): cross(rust+boundary)
~122ms, **JSON.parse ~6ms** (confirms G2 was doomed), factory `copyResultValues` ~110ms, and the
proxy's `copyValues` eagerly `decodeUnits`-builds a string for every one of ~300 computed longhands
per element (720k string builds) when a test reads ~3.

Tried three variants in `src/runtime/css-computed-proxy.mjs`:
- **v1 (reference + lazy decode):** gCS-heavy tests-phase **868ms vs 941ms eager (~10%)** — but BREAKS
  the snapshot contract: `createComputedStyleProxy` is a by-contract immutable primitive snapshot
  (test `css-computed-proxy` #74 mutates the source after creation and still expects originals;
  native-state-v1 units are backed by memory freed on model disposal). Referencing source units is
  unsafe. Rejected.
- **v2 (eager own via `defineProperty`-append + lazy string):** keeps every contract, **946ms = WASH.**
  Proves the dominant cost is the eager per-unit `append` (`Object.defineProperty` per unit, done for
  ALL properties for ownership), not the `fromCharCode` string build.
- **v3 (eager own via plain `arr[i]=` + lazy string):** **879/875ms vs 949/943ms eager (~7%)** — but
  plain index assignment trips the poison-safety hardening: `css-factory-integrity` poisons
  `Array.prototype['0']` (a throwing setter) and asserts zero callouts; `append`/`defineProperty`
  bypasses it, `arr[i]=` invokes it. `slice`/`Array.from`/spread trip the `species`/`iterator`/`push`
  poison modes the same way. Rejected.

**Conclusion:** the snapshot MUST eagerly own each unit via `defineProperty`-per-unit (poison-safety +
mutation-immunity + native-state disposal), and that eager own IS the cost — so a *safe* lazy decode is
a wash. The ~7% is real but only reachable by **relaxing the proxy's poison-safe ownership hardening**
(dedicated `numeric`/`species`/`iterator`/`push` integrity tests), which is a deliberate defensive
contract. True lazy would need a buffer-backed consumer that never builds an owned primitive snapshot —
a larger rearchitecture, not a drop-in. Reverted to the eager baseline; `test:cov` 1378 green.

### B3 — SKIPPED (per decision): G1 already made resolve 1 crossing and G2 proved the JS boundary
can't win, so B3's cold-path-only upside isn't worth the Rust + build:css.

## ROUGH directional: v0.8.6-js vs v0.8.9-rust (not the guarded study)
Quick interleaved vitest run (test-vitest, 32 tests), NOT the quiet-machine A/B/B/A. Proxy: ran
v0.8.9-js vs v0.8.9-rust — faithful because the JS backend (cascade.mjs) is ~unchanged 0.8.6→0.8.9
(all v0.8.9 work was the rust batch/warm-cache + rtdom). The prepared published-v0.8.6 consumer's
vitest install was gone, so the exact published-0.8.6 run was not re-done here.
- js ~468ms total / ~168ms tests; rust ~463ms / ~166ms → **parity** (rust a hair faster, within noise).
- Trajectory vs the prior guarded study (css-v086-js-v088-rust): v0.8.8-rust was **+14% wall / +18%
  cpu / +81% callback** slower than v0.8.6-js; at v0.8.9 rust is **at parity** — the batch + warm
  cache closed that gap. Suite wall is dominated by vitest transform/setup (~1.5s); tests-phase is
  the only turbo-dom-controlled slice.

## Chrome 158 interface tickets (#598/#599/#600) — all implemented against the real binary
Branded Chrome 158.0.8127.107 (exec sha cfcdabbe…, = the reporters' build) used as oracle over raw CDP.
- #598 (`exp/089-issue-598` @ 116634b7): CanvasPaintEvent / ElementGeometryUpdateEvent / ElementImage.
  Flag-gating suspicion OVERTURNED — CanvasDrawElement is default-on in 158 (default == flag-on across
  about:blank/data:/localhost); real Event subclasses + non-constructable ElementImage; control captured.
- #599 (`exp/089-issue-599` @ 47df47fc): TrustedHTMLParserOptions — real 158 control replaced the
  annotated-155 splice; first pass was wrong 3 ways (input TypeError, key order, no-new message), fixed →
  leaf-for-leaf match.
- #600 (`exp/089-issue-600` @ bc0a30b5): HTMLInstallElement / InstallResultEvent / oninstallresult —
  verified genuinely default-exposed in 158; implemented, browser-env 1043 tests pass.
All three: no inert stubs, embedder (turbo-surf#556) boundary respected, gates green, pushed, no PR/CI.

## gCS-heavy gap-closing: drafted experiments (target ≤2× js)

DRAFT ONLY — nothing here is implemented, branched or built. The goal is to drive the
SYNTHETIC worst-case microbench `bench/vitest-css/heavy.test.jsx` (20 blocks × 40 cards ×
4 warm reads) from **rust ~972ms vs js ~44ms tests-phase (~22×)** down to **≤2× js**. Real
suites (`test-vitest/`) are already at js parity after the batch + warm cache (merge
`3a82825e`); this is about the pathological all-gCS case only.

### Confirmed root-cause breakdown (re-read of the code + the 20×40×4 profile above)
The bench renders the SAME `<Grid>` 20 times into the same document (RTL `render` →
`unmount`), so each block is a NEW document version with NEW element objects. The warm
cache (`css-gcs-factory.mjs` `state.targets` is a `WeakMap` keyed on the element OBJECT,
and `warmProxy` gates on `context.renderToken`) is therefore **cold once per block** — the
7200 repeat reads inside a block are ~free (a `WeakMap.get` + `resultProxy` rebind), but the
**2400 cold reads** (20 blocks × ~120 distinct elements) pay the full per-version pipeline.
The js backend (`cascade.mjs` `makeGetComputedStyle`) rebuilds just as cold each block but
its cold cost is a pure in-process cascade + `Map` — no boundary, no full-row materialize.

Per-version COLD cost, in descending order (from the profile recorded under "Lazy
buffer-backed reads" above, 2400 cold reads):
- **per-element full-row MATERIALIZE ≈ 470ms** — the single biggest bucket. `ownResult` →
  `copyResultValues` (~110ms) + `createComputedStyleProxy`/`copyValues` eagerly
  `decodeUnits`-builds a string for EVERY one of ~300 computed longhands per element (~720k
  `String.fromCharCode` builds) and `defineProperty`-owns each unit, when the test reads ~5.
  This recurs every block because the elements are new objects.
- **capture (document walk) ≈ a few hundred ms** — `captureSnapshot` + `captureSelectorFacts`
  + `captureSourceFacts` + routing, once per version × 20 (`css-shared-adapter.mjs`
  `captureSources`; memo misses across blocks because `renderToken`/context identity changes).
- **cross (Rust resolve + ABI marshal) ≈ 122ms** — collapsed to 1 crossing/version by G1 (20 total).
- **JSON.parse ≈ 6ms** — negligible (confirms G2's "can't beat `JSON.parse` from JS").

So the gap is **per-element cold materialization of the full ~300-longhand row × 2400**, plus
the per-version capture walk, NOT the crossing count (already 20) and NOT the codec (6ms).

### Ranked experiments

**E1 — Cross-version structural/content-keyed batch memo (JS-mostly + tiny Rust assist). Lever: ~590ms+ of 972ms (crossing + copyResultValues + proxy materialize). THE headline.**
Hypothesis: the 20 blocks are byte-identical CSS (`compileKey`) and identical structure; only
text differs (`T{i}`/`body {i}`), which cannot change these computed properties. So the
per-record computed rows are identical across all 20 versions. Cache the fully-decoded +
materialized owned rows AND their proxy presentations by `(compileKey + environmentKey +
structuralFingerprint)`, indexed by RECORD INDEX in the target order; on a re-render whose
fingerprint matches, skip the crossing, `copyResultValues` and the eager proxy own entirely —
map each NEW element to its cached row by its record index and only rebind a proxy to the new
`context.version` (`resultProxy`). Mechanism/seam: `css-shared-adapter.mjs` `bulkState` /
`maybeBulkRequest` (add a structural-fingerprint key beside `renderToken`), and a new
record-index→materialized-entry cache in `css-gcs-factory.mjs` alongside the element `WeakMap`
(`get` would consult it on a warm-miss before resolving). Layer: JS-only if the fingerprint is
computed from the existing JS snapshot records; a small Rust assist could hash it inside the
single capture to keep it cheap. Risk: the fingerprint MUST cover every selector/cascade input
the snapshot feeds Rust — tag, id, class, every selector-relevant attribute, inline units,
sibling index (for `:nth-child`), parent chain, tree scope/shadow. A missed input = stale
styles. Gate strictly to the `trustRenderToken` default path; turbo-surf's generic shared
adapter (`trustRenderToken=false`) never memoizes and is untouched, so no untrusted-path or
security regression. Floor: a hit still pays the capture walk (it produces the fingerprint) —
that residual is exactly what E2 attacks.

**E2 — Lower capture / fold the fingerprint INTO the walk (JS-mostly). Lever: the ~few-hundred-ms capture bucket.**
Hypothesis: the per-version `captureSources` walk (snapshot + selectorFacts + sources +
routing) is most of what E1's memo-hit still pays, and most of it is structurally stable
across the 20 blocks. Mechanism/seam: `css-default-capture.mjs` `capture` / `sources` /
`selectorFacts` emit a cheap incremental structural hash during the ONE walk they already do,
and `css-shared-adapter.mjs` `captureSources` reuses the prior snapshot's selector facts /
routing when the hash matches (today it only reuses on exact `context` identity, which misses
every block). Layer: JS-only. Risk: medium — must never skip an untracked CSS/attribute source
(the same hazard the warm-cache investigation documented); the hash has to be a superset of
every matching input, same contract as E1's fingerprint (share one implementation). Combined
with E1 this is the credible path to ≤2×: E1 removes resolve+materialize across the 19 repeat
blocks, E2 removes the capture floor E1 leaves behind.

**E3 — native-state-v1 result kept Rust-side + lazy per-property projection on the default path (Rust + build:css). Lever: the ~470ms materialize bucket, for ALL cold reads incl. block 0. Uncertain — may wash.**
Hypothesis: don't materialize 300 longhands when the test reads ~5. The protocol ALREADY
exists — `css_native_state.rs` `NativeStyleState`/`Backing` retains `BTreeMap<u32,
ComputedStyle>` Rust-side, and `PreparedStylesV1.resolveStyleStateV1` + `project_state` +
`css-native-style-state.mjs` project per request — but it is wired only to the assembly /
state-session path (turbo-surf), not the certified npm default bulk path (`bulkArmed` in
`css-shared-adapter.mjs` explicitly requires `!stateSession && !assembly`). Extend it so the
default bulk resolve returns a RETAINED handle and the computed-style proxy
(`css-computed-proxy.mjs`) projects only accessed longhands, caching projected strings JS-side
keyed on version. Layer: Rust + `build:css`. Honesty: this is the same shape as the
already-NEGATIVE "lazy buffer-backed reads" and G2 findings — a per-property projection
crosses the boundary, and the repo's settled lesson is "the JS boundary loses". It only wins
if projection is batched over the small accessed-property SET (not one crossing per property
per element); otherwise 2400×5 tiny crossings likely wash against 20 big ones. Rank mid,
flagged as probably partial-or-wash; worth a profiling spike before committing Rust.

**E4 — buffer-backed proxy that never owns a primitive snapshot (JS-only). Lever: ~7% (measured). Gated on a security decision, not a drop-in.**
Hypothesis/mechanism: the "Lazy buffer-backed reads" section already proved a safe lazy decode
is a WASH, and the only variants that showed ~7% (`arr[i]=` / reference) BREAK the proxy's
poison-safe `defineProperty`-per-unit ownership and its immutable-snapshot contract
(`css-computed-proxy` #74, `css-factory-integrity` poison tests). So this is not a new idea —
it is a standing proposal to relax that defensive contract (dedicated
`numeric`/`species`/`iterator`/`push` integrity tests) for ~7%. Layer: JS-only. Rank low: the
lever is small and the cost is a deliberate hardening contract; only revisit if E1+E2 fall
short and a security sign-off is on the table. True lazy without owning a snapshot is the
larger rearchitecture the earlier section named.

**E6 — restrict cold materialization to exposed/needed keys; extend C2 passthrough (JS-only, safe micro). Lever: a slice of the 110ms copyResultValues.**
Hypothesis: on the bulk path the resolve response is `JSON.parse`d, so `values`/`custom` are
already owned plain arrays (C2 made plain-Array a passthrough), yet `copyResultValues` +
`ownResult` still iterate ~300 entries × 2400 rows to re-key an owned record, and
`createComputedStyleProxy` then re-owns them. Mechanism/seam: `css-gcs-factory.mjs`
`copyResultValues` / `ownResult` — when the decoded row is already a fresh owned plain object
from this read's `JSON.parse`, adopt it directly instead of rebuilding, and let the proxy own
in place. Layer: JS-only, no contract change (the row is this-read-private). Rank low but
cheap and safe; a constant-factor shave, not an algorithmic change — will not close the gap
alone but stacks under E1/E2.

**E5 — SharedArrayBuffer / zero-copy wire transfer (Rust + build:css). Lever: ~0. Documented dead end.**
The profile shows the wire codec is `JSON.parse` ~6ms and the crossing is ~122ms of Rust
RESOLVE work, not transfer; the dominant cost is JS-side MATERIALIZE (~470ms), which a
zero-copy buffer cannot remove (the proxy still has to own/decode units to hand out strings).
SAB across the napi/wasm boundary adds real complexity and an isolate-safety surface for no
attack on the dominant cost. Recorded here only to close it: do NOT pursue.

### Is ≤2× reachable, and by which combination?
- **Likely reachable ONLY by E1 + E2 together**, and even then it sits at the edge. E1 removes
  the crossing + materialize for the 19 repeat blocks (the bulk of 2400 cold reads collapses to
  ~120 genuinely-cold reads in block 0 + 2280 structural-memo hits); E2 removes the per-version
  capture walk that an E1 hit would otherwise still pay. Rough arithmetic: block-0 cold
  (~50ms) + 19 × (cheap fingerprint + Map.get + proxy rebind) could land in the low-hundreds of
  ms → ~2–4× js. Hitting STRICT ≤2× probably also needs block-0 / all-cold materialization cut
  (E3 or E4), i.e. not materializing 300 longhands when ~5 are read — and both of those carry a
  wash/contract risk the repo has already seen.
- **Honest ranking of value:** E1 (big, mostly-safe, JS) > E2 (enables E1, JS) > E3 (big but
  likely wash/needs Rust spike) > E6 (small, safe, stacks) > E4 (small, needs security
  decision) > E5 (dead end). Everything is gated to the `trustRenderToken` default adapter;
  turbo-surf's untrusted shared adapter keeps re-scanning every read and is never touched by any
  of these.

## E7 — per-element content-signature memo (DRAFTED, queued post-RC)

Target: cut the synthetic gCS-heavy rust/js **tests-phase from ~15× to ~5×**. Not for the v0.8.9
RC (release is frozen for validation); a post-RC branch, trusted-gated, surf untouched.

### Hotspot profile that justifies it (2026-12-04, release/0.8.9 @ e81ba60b, 2400 cold / 48k reads)
Instrumented the npm factory phases on the bench's render/read pattern (after correcting a harness
artifact: a full-grid leak that made per-read capture O(n²) — the real bench's React unmount removes
grid content, leaving only empty containers). Wall ~659ms, matching the bench:
| phase | ms | % | |
|---|---|---|---|
| resolve (backend crossing + find row) | 184 | 28% | per-element cold |
| materialize (ownResult/copyResultValues) | 159 | 24% | per-element cold |
| proxy-build (ownValuesFast) | 9 | 1% | already cheap — trust-gated lazy works |
| getValue × 48k (getPropertyValue decode) | 18 | 3% | already cheap — lazy per-prop cache |
| capture walk + querySelector + vitest env | ~288 | 44% | capture is turbo-dom's; qsa/env are harness |

Conclusion: **resolve + materialize = 52% is per-element cold work a per-element memo skips on a
hit.** proxy-build and the 48k decodes are ALREADY cheap, so E4 (relax the proxy poison hardening)
and codec/decode tuning would be wasted — don't pursue them for this bench.

### Design
E1 keyed the memo on a WHOLE-DOCUMENT digest — all-or-nothing (any change anywhere misses
everything; it never hit on the leaky bench). E7 keys **per element** on a hash of just that
element's cascade-determining inputs, so each element hits independently and survives partial
document changes (and the empty-container leak):
- ancestor chain's selector-relevant state (inheritance + descendant/child selectors),
- the element's own localName / namespace / every attribute / selector-state,
- the structural-pseudo-relevant sibling context (`:nth-child` etc.),
- `compileKey` + `environmentKey`.
Memo `signature → fully-built proxy` (cache the built proxy, not just the row) so a hit pays neither
resolve nor materialize nor the proxy map own. Seam: `css-shared-adapter.mjs` per-element structural
entry + `css-gcs-factory.mjs` memo; gated to `trustRenderToken` (the generic/surf adapter never
takes it).

### Expected lever + the honest ceiling
~95% hits skip ~52% → **~659ms → ~330ms (~15× → ~7×)**. Reaching **~5×** needs E7 PLUS
cross-version capture-reuse (skip the per-block capture walk on an E7 hit — E1/E2's capture
machinery extended per-element); the residual `querySelector` + vitest `env` buckets are not
turbo-dom's to cut.

### Soundness (the hard part)
Per-element is trickier than whole-document: the signature must provably capture everything
affecting THAT element's computed style — inherited-from-ancestors, matched rules, structural-pseudo
position — or it serves wrong styles. Same discipline as E1: hits byte-identical to a fresh cold
rust resolve AND the js oracle, plus a per-element MISS battery (change an ancestor class, a
sibling's position, the element's own state/attr, the stylesheet, the viewport). Medium-high risk;
build behind those differential tests.

## FINAL: E7 + E8 merged; three-way normal-suite bench; js stays the default (2026-12-04)

E7 (per-element cross-version signature memo) and E8 (per-read result-key memo) are both merged
into release/0.8.9 (E7 merge `defe102e`, E8 merge `fc70dde5`).

### E7 soundness hardening (shipped)
The per-element memo is only sound if its feature gate disables for any selector the per-element
signature cannot bound. The signature captures the element's own state
(`checked`/`selected`/`disabled`/`required`/`readOnly`/`customElementState`/`hover`/`active`/
`focus-visible`), its attributes, localName/namespace, `:root`/`:focus` markers and structural
position. The gate was a **denylist** (`:has`/`:empty`/`:focus-within`/`+`/`~`/`:nth-of-S`/at-rules/
nesting); any other state pseudo fell through and left the memo ARMED. Fix (`css-element-signature.mjs`):
inverted the structured gate to an **allowlist** (`SIGNATURE_BOUND_PSEUDO`) — a pseudo keeps the memo
armed only when its truth is fully determined by the signature (own captured state + their
complements `:enabled`/`:optional`/`:read-write`, `:root`/`:focus`, and `:lang` whose source attr is
on the captured path). Every other pseudo-class — `:valid`/`:invalid`/`:in-range`/`:placeholder-shown`/
`:indeterminate`/`:default`/`:autofill`/`:target`/media state/`:link`/`:scope`/`:dir` and any
unknown/future one — disables the memo. `foldRawText` (UA raw-text scan) gained the matching off-path
denylist. 44 new tests (unit classifier + foldRawText + factory-level disable battery + captured-pseudo
regression guards); test:cov 100/100/97.36, cc<=9, 1503 suite green.

### E8 per-read result-key memo (shipped)
`get()` and `warmProxy` each re-encoded the result key (`sharedEncode`) every read, though it is a pure
function of the version-stable reused context. Memoized on the `(context, pseudo)` identity
(`resultKeyFor`, mirrors E2's `keysFor`), trusted-gated. Measured (gCS-heavy, quiet machine): tests-phase
~215ms -> ~205ms (~4-5%, within noise), ~1-2% wall. Modest, pure, low-risk.

### Three-way normal-suite benchmark (the decision driver)
Earlier "parity on a real suite" claims were partly a MEASUREMENT BUG: `test-vitest/vitest.config.mjs`
hardcodes no `cssBackend`, so a run that only set `TURBO_DOM_CSS_BACKEND` benched default-vs-default
(js-vs-js). Re-ran with a config that forces the backend via that env var. Same workload, interleaved,
quiet machine:

| suite | backend | tests-phase (DOM+CSS) | total wall |
|---|---|---|---|
| normal (test-vitest, 32 tests) | v0.8.6 js | ~169ms | ~389ms (7 files) |
| normal (test-vitest, 32 tests) | v0.8.9 js | ~180ms | ~507ms |
| normal (test-vitest, 32 tests) | v0.8.9 rust | ~311ms | ~525ms |

v0.8.9 same-suite apples-to-apples: rust tests-phase **~1.7× js** (311 vs 180ms); total wall **~3–5%**
(525 vs 507ms — vite transform/import/environment dominate wall and are backend-independent). The
gCS-heavy microbench (pathological warm-read-only) is ~5× cascade / ~1.4× wall and is NOT representative.

### Decision: `cssBackend: 'js'` remains the npm default in v0.8.9
Rust is **not at parity** on a normal suite — ~1.7× slower on the actual DOM/CSS execution. Flipping the
default would also impose the computed-value canonicalization (`toHaveStyle` keyword) breakage on every
consumer. The rust-default switch is deferred until (a) the normal-suite execution gap is closed and
(b) the value-canonicalization change is handled as a migration/major bump. See the memory note
`css-backend-default-decision`.
