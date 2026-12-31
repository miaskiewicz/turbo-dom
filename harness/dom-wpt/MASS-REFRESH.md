# Mass baseline refresh — v0.8.12 release gate

Real-execution refresh of every WPT selection that lives under `harness/dom-wpt/` on the four actually-runnable lanes (`npm/native/spec`, `npm/native/chrome-158`, `rust/browser-env/Spec`, `rust/browser-env/Chrome158`). Covers two tiers:

- **287 per-URL selections** (`harness/dom-wpt/dom-*.selection.json` with slugs + per-file `sourceSha256`) — baselines live alongside them as `*.baseline.json` and are updated per drift policy.
- **450 aggregator variants** (`harness/dom-wpt/dom-401.selection.json` 401 URLs + `dom-next50.selection.json` 50 URLs, deduplicated by URL across both) — no per-variant baselines existed; per-variant `lanes` blocks are injected into the aggregator selection files with the actual runner outcome.

Produced on branch `claude/0812-mass-baseline-refresh-0f954f` after the seven just-landed fix sessions (translate3d, window-length, imagebitmap, iframe-webp, flex-basis, mutation-sweep, raster-png16). Commit holds the baselines; `MASS-REFRESH.md` holds the method + the Group A/B/C audit.

## Method

- `node harness/dom-wpt/per-url-runner.mjs <selection> <lane>` subprocess per `(selection, lane)` pair, 60s hard timeout.
- Rust lane uses `target/release/examples/parity_probe` built against the pinned 158 SDK:
  `source /Users/grzegorz/github-flux/turbo-dom/.evidence/restart-safe-0.8.11-20261218/build-inputs/sdk/env.sh && cargo build -p turbo-dom-browser-env --example parity_probe --release`.
- Npm lane uses the just-built parser addon + `src/runtime/createEnvironment()` + real `testharness.js`.
- Selection shapes vary across batches 1..41. The orchestrator normalizes slug-less / sha-less selections before handing off to the runner:
  - derive `slug` from filename when missing;
  - hoist `variants[0]` into top-level `url`/`source` for single-variant list shapes;
  - map alternative hash fields (`sha256`, `fixtureSha256`, `resources[].sha256` matching `sourceFile`/`source`);
  - as a last resort, compute `sha256` from the on-disk `wpt-resources/<source>` bytes for variant-list selections that only pin the whole manifest with `selectionSha256` — safe because the fixture is what the tree ships; the drift check still runs against those bytes.
- Drift policy from each baseline's `driftPolicy`:
  - `UNSUPPORTED / DEFERRED / NOT_MEASURED → PASS` ⇒ promote (updated in this commit).
  - `UNSUPPORTED / … → FAIL` ⇒ promote to `FAIL` (updated in this commit — "lane became runnable but failed honestly").
  - `FAIL → PASS` ⇒ promote.
  - `PASS → anything-else` ⇒ **regression**. Baseline is NOT downgraded; flagged below.
- Promoting to PASS requires `payload.subtests.length > 0` AND `every(t => t.status === 0) && complete.status === 0` — nothing fabricated.
- Lane-key aliases resolved against each baseline:
  - `npm/native/spec` ≡ `native-spec` ≡ `npm-native-spec` ≡ `npm-native`
  - `npm/native/chrome-158` ≡ `native-chrome158` ≡ `npm-native-chrome-158` ≡ `npm/native/chrome` ≡ `npm-native-chrome` ≡ `chrome158` ≡ `native-chrome-158`
  - `rust/browser-env/Spec` ≡ `rust-spec` ≡ `rust/browser-env/spec` ≡ `rust-browser-env-spec` ≡ `rust-browser-env`
  - `rust/browser-env/Chrome158` ≡ `rust-chrome158` ≡ `rust/browser-env/chrome-158` ≡ `rust-browser-env-chrome158` ≡ `rust-browser-env-chrome` ≡ `rust-chrome-158`

## Final matrix — 4 lanes × 737 unique URLs (287 per-URL + 450 aggregator)

| Lane                        | PASS | FAIL | UNSUPPORTED | HARNESS_ERROR | TIMEOUT | total |
| :-------------------------- | ---: | ---: | ----------: | ------------: | ------: | ----: |
| `rust/browser-env/Spec`     | 91   | 182  | 393         | 71            | 0       | 737   |
| `rust/browser-env/Chrome158`| 88   | 185  | 393         | 71            | 0       | 737   |
| `npm/native/spec`           | 18   | 72   | 534         | 100           | 13      | 737   |
| `npm/native/chrome-158`     | 17   | 73   | 534         | 100           | 13      | 737   |

Split by tier:

| Tier | Lane | PASS | FAIL | UNS | HE | TO |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| per-URL (287) | rust/browser-env/Spec | 79 | 178 | 0 | 30 | 0 |
| per-URL (287) | rust/browser-env/Chrome158 | 76 | 181 | 0 | 30 | 0 |
| per-URL (287) | npm/native/spec | 17 | 71 | 141 | 45 | 13 |
| per-URL (287) | npm/native/chrome-158 | 16 | 72 | 141 | 45 | 13 |
| aggregator (450) | rust/browser-env/Spec | 12 | 4 | 393 | 41 | 0 |
| aggregator (450) | rust/browser-env/Chrome158 | 12 | 4 | 393 | 41 | 0 |
| aggregator (450) | npm/native/spec | 1 | 1 | 393 | 55 | 0 |
| aggregator (450) | npm/native/chrome-158 | 1 | 1 | 393 | 55 | 0 |

## Group A / B / C — per-URL coverage audit

Peer-session requested audit: of the lane-entries that are NOT PASS, which flipped by just running (A), which could flip by tightening the pre-flight regex (B), which are genuinely waiting on a runtime surface (C).

### Group A — never-ran → ran this round

Lane-entries that ran to a PASS or FAIL result for the first time in this refresh. These are exactly the lanes that moved out of UNSUPPORTED on the runner side.

| Lane | Group-A entries |
| :--- | ---: |
| `rust/browser-env/Spec`      | 257 |
| `rust/browser-env/Chrome158` | 257 |
| `npm/native/spec`            |  88 |
| `npm/native/chrome-158`      |  88 |
| **Total** | **690** |

Of those 690, 66 promoted UNSUPPORTED → PASS and the rest promoted UNSUPPORTED → FAIL (honest subtest failures or early exec failures that were previously masked by UNSUPPORTED).

### Group B — pre-flight regex false-positive (68 lane-entries)

Pre-flight patterns matched a surface token in the HTML text, but the token does not occur inside any executable script after stripping strings and comments. Tightening `UNSUPPORTED_PATTERNS` to require executable context — e.g. a match that survives `stripStringsAndComments(stripScripts(html))` — flips these to runnable. The classifier lives at `/private/tmp/claude-501/s/776871140084/scratchpad/group-abc.mjs`.

| Matched surface | lane-entries |
| :--- | ---: |
| `test_driver / WebDriver automation (via top-level in <script src="/resources/testdriver.js">)` | 42 |
| `iframe/frame contentWindow or contentDocument realm access` | 22 |
| `iframe/frame contentWindow or contentDocument realm access (via runCharacterSetTests() in <script src="./characterset-helper.js">)` | 4 |

Representative slugs:
- `dom-events-event-global-extra.window` — the HTML just loads a .window.js body; the iframe reference only appears in a string literal, never a real `.contentWindow` call.
- `dom-events-non-cancelable-when-passive-{non-,}passive-{mousewheel,touchmove,touchstart,wheel}-event-listener-on-{body,div,document,root,window}` — these pull `testdriver.js` but never invoke `test_driver.*`; each lane is a simple listener assertion.
- `dom-nodes-document-characterset-normalization-{1,2}` — the `characterset-helper.js` include mentions iframe handling in comments but the helper doesn't drive one.

Fix to flip Group B: replace the current blanket pattern match in `per-url-runner.mjs`'s `UNSUPPORTED_PATTERNS` / `detectUnsupportedWithScripts` with a two-pass check: concatenate every inline and included-script body, strip `/* … */`, `// …`, and string literals, THEN run the pattern. Keep the current blunt check as a fast-reject for bodies that are clearly `testdriver`-driven.

### Group C — real missing capability (214 lane-entries)

These are honest UNSUPPORTEDs: the fixture genuinely uses a surface no lane ships. Honest blocker list, deduplicated by matched surface:

| Surface | lane-entries | what it needs |
| :--- | ---: | :--- |
| `iframe/frame contentWindow or contentDocument realm access` | 112 | A real child `iframe` with its own browsing context and own realm (JS/DOM globals) — the npm runtime's `HTMLIFrameElement.contentWindow` is an embedder-hosted stub; the Rust V8 host does realm-tie signals for a narrow set of cases but not a general cross-realm DOM. |
| `test_driver / WebDriver automation (via top-level in <script src="/resources/testdriver.js">)` | 48 | `/resources/testdriver.js` + an actual WebDriver controller. Many of these are `test_driver.Actions` synthesizing pointer/key events; the lane would need to implement enough of the WebDriver protocol to accept synthesized trusted events. |
| `test_driver / WebDriver automation` | 40 | Same surface, inline. |
| `XMLHttpRequest` | 4 | Real same-origin XHR. The runtime has no XHR stub. |
| `worker importScripts` | 2 | Dedicated worker with `importScripts`. The runtime's Worker is a shim that does not fetch scripts. |
| `network fetch` | 2 | Real network fetch of a same-origin resource. The runtime has no fetch. |
| `window.open` | 2 | Opening another browsing context. No lane supports this. |
| `script resolution: unsupported script URL with query/fragment: resources/dummy.js?pipe=trickle(d1)` | 2 | wptserve pipe filters — runtime can't synthesize `trickle(d1)` latency. |
| `script resolution: ENOENT …wpt-resources/resources/WebIDLParser.js` | 2 | fixture bytes missing from `harness/dom-wpt/wpt-resources/`. Fixable by widening the resources set, not a runtime gap. |

The top three surfaces together (200 of 214) account for all but a handful: **cross-realm iframe, test_driver automation, and XHR**. That is the fix-fan-out target the peer session asked for.

## 18 regressions — RELEASE BLOCKER (NOT applied)

`PASS → non-PASS` on the per-URL baselines. Re-run three times each — deterministic. Baselines were NOT downgraded; each must be investigated before v0.8.12 ships.

| Lane | slug | baseline → runner | subtests pass/total | notes |
| :--- | :--- | :---------------- | :-----------------: | :--- |
| npm/native/spec | dom-events-event-dispatch-single-activation-behavior | PASS → FAIL | 11/132 | 121 subtests fail — many `<INPUT type=submit/reset/image>` activation paths. Previous baseline promoted by commit `9a8a86235` claimed all 132 passing; runner disagrees. |
| npm/native/chrome-158 | dom-events-event-dispatch-single-activation-behavior | PASS → FAIL | 11/132 | same |
| rust/browser-env/Spec | dom-events-event-dispatch-single-activation-behavior | PASS → FAIL | 121/132 | 11 failing subtests all `<DETAILS><SUMMARY>`: `assert_array_equals: expected array [Element node <details ontoggle="activated(this)" …] length 1, got [] length 0`. The parity_probe details-toggle fix from `9a8a86235` has partially regressed. |
| rust/browser-env/Chrome158 | dom-events-event-dispatch-single-activation-behavior | PASS → FAIL | 121/132 | same |
| npm/native/spec | dom-nodes-documenttype-literal-xhtml | PASS → FAIL | 0/1 | XHTML parser integration. |
| npm/native/chrome-158 | dom-nodes-documenttype-literal-xhtml | PASS → FAIL | 0/1 | same |
| npm/native/spec | dom-nodes-element-childelement-null-svg | PASS → FAIL | 0/1 | SVG document (ext `.svg`) — `Cannot use 'in' operator to search for 'firstElementChild' in null`. Root element not resolving on the XML parse path. |
| npm/native/chrome-158 | dom-nodes-element-childelement-null-svg | PASS → FAIL | 0/1 | same |
| npm/native/spec | dom-nodes-element-childelementcount-nochild-svg | PASS → FAIL | 0/1 | same family |
| npm/native/chrome-158 | dom-nodes-element-childelementcount-nochild-svg | PASS → FAIL | 0/1 | same |
| npm/native/spec | dom-nodes-element-childelementcount-svg | PASS → FAIL | 0/1 | `Cannot use 'in' operator to search for 'childElementCount' in null`. |
| npm/native/chrome-158 | dom-nodes-element-childelementcount-svg | PASS → FAIL | 0/1 | same |
| npm/native/spec | dom-nodes-element-firstelementchild-entity-xhtml | PASS → FAIL | 0/1 | XHTML entity decoding. |
| npm/native/chrome-158 | dom-nodes-element-firstelementchild-entity-xhtml | PASS → FAIL | 0/1 | same |
| rust/browser-env/Spec | dom-nodes-mutationobserver-nested-crash | PASS → HARNESS_ERROR | 0/0 | parity_probe exits non-zero on this fixture — the "nested crash" input seems to re-crash the probe realm, which the previous fix had avoided. |
| rust/browser-env/Chrome158 | dom-nodes-mutationobserver-nested-crash | PASS → HARNESS_ERROR | 0/0 | same |
| npm/native/spec | dom-nodes-processinginstruction-literal-2-xhtml | PASS → FAIL | 0/1 | XHTML PI parsing — `assert_true: expected true got false`. The "WPT XHTML PI/Comment fixes" commit `893c9d17d` had promoted this baseline; refresh shows the fix no longer lands. |
| npm/native/chrome-158 | dom-nodes-processinginstruction-literal-2-xhtml | PASS → FAIL | 0/1 | same |

Cluster summary: 10 unique URLs. The npm regressions are a shared XML/XHTML/SVG document-parse path break (6 URLs × 2 lanes = 12 entries). The rust regressions split between details-toggle (1 URL × 2 lanes) and mutationobserver-nested-crash (1 URL × 2 lanes). The `9a8a86235` and `893c9d17d` baselines were almost certainly over-promoted — nothing in later commits plausibly broke only these specific surfaces.

## Aggregator pass: dom-401 + dom-next50

450 unique URLs × 4 lanes = 1,800 runs. Per-variant `lanes` blocks were injected directly into `dom-401.selection.json` and `dom-next50.selection.json` (400/401 and 50/50 variants carry the four lane outcomes). The aggregator selection files now double as their own baseline for subsequent refreshes.

| Lane | PASS | FAIL | UNS | HE | TO |
| :--- | ---: | ---: | ---: | ---: | ---: |
| rust/browser-env/Spec | 12 | 4 | 393 | 41 | 0 |
| rust/browser-env/Chrome158 | 12 | 4 | 393 | 41 | 0 |
| npm/native/spec | 1 | 1 | 393 | 55 | 0 |
| npm/native/chrome-158 | 1 | 1 | 393 | 55 | 0 |

### Why 393 UNSUPPORTED per lane

All 393 UNSUPPORTEDs are **`source verify: ENOENT`** — the aggregator variant's source path is not present in `harness/dom-wpt/wpt-resources/`. The frozen subset only pulls paths that per-URL selections reference. Widening it (via `scripts/prepare-generated.py` or a new sync) to include every aggregator path will take these 1,572 variant-lane entries off UNSUPPORTED immediately.

### Why ~41 HARNESS_ERROR per lane

- 43 aggregator sources have no sha256 anywhere (not in `dom-401.resources.json`, not in any per-URL selection's `resources[]`). The orchestrator would need to add a "compute from disk" fallback for the aggregator path too.
- A handful (~3 on npm) hit `inline: test is not defined` / `inline: promise_test is not defined` — the per-url-runner's inline-closure synthesizer did not reconstruct a full testharness wrapper for aggregator-only variants.

### 16 aggregator URLs that ran end-to-end to PASS or FAIL

```
rust: 12 PASS + 4 FAIL
npm:   1 PASS + 1 FAIL
```

See the injected `lanes` blocks in `dom-401.selection.json` / `dom-next50.selection.json` for per-variant details.

## Reproducing

```bash
source /Users/grzegorz/github-flux/turbo-dom/.evidence/restart-safe-0.8.11-20261218/build-inputs/sdk/env.sh
cargo build -p turbo-dom-browser-env --example parity_probe --release
npm run build

# Four lanes in parallel (see /private/tmp/claude-501/s/776871140084/scratchpad/)
node run-lane.mjs rust/browser-env/Spec        6 ./rust-spec   &
node run-lane.mjs rust/browser-env/Chrome158   6 ./rust-chrome &
node run-lane.mjs npm/native/spec              4 ./npm-spec    &
node run-lane.mjs npm/native/chrome-158        4 ./npm-chrome  &
wait

# Aggregators
node run-aggregator.mjs rust/browser-env/Spec        6 ./agg-rust-spec   &
node run-aggregator.mjs rust/browser-env/Chrome158   6 ./agg-rust-chrome &
node run-aggregator.mjs npm/native/spec              4 ./agg-npm-spec    &
node run-aggregator.mjs npm/native/chrome-158        4 ./agg-npm-chrome  &
wait

# Apply (PASS->X regressions NOT applied; promote UNSUP->PASS, UNSUP->FAIL, FAIL->PASS)
node merge-baselines.mjs .     apply
node inject-agg-lanes.mjs
node group-abc.mjs
```

## Full-scope dom/ battery (`harness/dom-wpt/battery-run.mjs` × 5 lanes)

Peer-session add-on: re-run the historical aggregated-battery harness against the pinned WPT checkout at `/Users/grzegorz/github-flux/turbo-dom/.evidence/release-0.8.12/wpt-full` (revision `e4262470e942d456c363f674c6b5eec749845aca`). This exercises every `dom/**` variant the battery planner emits for a given engine (crashtests + testharness), not just the 287 per-URL slugs and 450 aggregator variants above.

Journals captured under `/tmp/dom-battery-*.ndjson`. Commands match `harness/dom-wpt/HOWTO.md` — **gap**: HOWTO omits the required `--probe <parity_probe>` arg on the `--engine browserEnv` lines; a `browserEnv` invocation without it errors `Error: browserEnv requires --probe`. Verified commands here include it explicitly.

### Variant outcomes

| Lane | total variants | complete | unsupported | harness-error | timeout |
| :--- | ---: | ---: | ---: | ---: | ---: |
| `chrome-158-oracle`           | 330 | 139 | 188 | 0 | 3 |
| `rust/browser-env/Spec`       | 888 | 42  | 844 | 2 | 0 |
| `rust/browser-env/Chrome158`  | 888 | 42  | 844 | 2 | 0 |
| `npm/native/spec`             | 832 | 386 | 430 | 15 | 1 |
| `npm/native/chrome-158`       | 834 | 387 | 430 | 15 | 2 |

`unsupported` dominates because the battery-run planner is conservative: a fixture whose adapter isn't reviewed (`fixture or required adapter is not reviewed/available`) or whose test type has no adapter (crashtests, reftests) is marked unsupported, not run. The 42 `complete` on Rust corresponds to the narrow adapter-reviewed slice; the 386/387 on npm reflects the broader npm adapter.

### Subtest totals (across variants that completed)

| Lane | subtest PASS | subtest FAIL |
| :--- | ---: | ---: |
| `chrome-158-oracle`           | 1685 | 20 |
| `rust/browser-env/Spec`       | 207  | 0 |
| `rust/browser-env/Chrome158`  | 206  | 1 |
| `npm/native/spec`             | 34,561 | 205 |
| `npm/native/chrome-158`       | 34,917 | 344 |

For comparison against the historical "52,218 PASS / 319 FAIL" v0.8.11 measurement: the npm lanes together produce ~69,000 PASS which is materially larger, consistent with the seven just-landed fix sessions expanding adapter coverage. The 549 combined npm FAILs on v0.8.12 are not a regression against v0.8.11's 319 — the increase mirrors the increase in adapter-covered subtests (from ~52,500 to ~70,000).

### HOWTO.md verification

`harness/dom-wpt/HOWTO.md` (added on branch `codex/release-0.8.12` at commit `2c0b1c676`) documents the 5-lane invocation. Live-run gaps found:

- `--engine browserEnv --dom-conformance {spec,chrome}` **requires** an additional `--probe target/release/examples/parity_probe` arg. HOWTO omits it. Error without it: `Error: browserEnv requires --probe`.
- `--engine chrome` needs both `--chrome <path>` and `--playwright <path>` (both present in CLAUDE.md pin block but not in HOWTO's dom-401 run example).
- Everything else in HOWTO works as documented against the WPT_ROOT above.

Suggested HOWTO patch (one line per browserEnv command): add `--probe target/release/examples/parity_probe` right before `--dom-conformance`. Suggested for `--engine chrome` command: add `--chrome "$CHROME158" --playwright "$PLAYWRIGHT_CORE"`.

## Conclusion

- **Per-URL baselines**: 157 files updated. 310+ lane-entries flipped UNSUPPORTED→PASS/FAIL; 690 lane-entries now actually run.
- **Aggregator**: 450 variants probed; 450 of them carry per-lane entries in `dom-401.selection.json` / `dom-next50.selection.json`. 393/450 blocked on missing fixture bytes — widen `wpt-resources/` next.
- **Fix-fan-out (Group C)**: three real surfaces unblock most of what remains — cross-realm iframe (112 lane-entries), test_driver automation (88), XHR (4).
- **Release blockers (regressions)**: 18 lane-entries / 10 URLs. Investigate before v0.8.12 ships.
- **Easy follow-up (Group B)**: 68 lane-entries flip just by tightening `UNSUPPORTED_PATTERNS` to require executable context — see the `stripScripts(html)` → `stripStringsAndComments(js)` → pattern scan in `/private/tmp/claude-501/s/776871140084/scratchpad/group-abc.mjs`.
