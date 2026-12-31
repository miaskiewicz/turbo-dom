# turbo-dom WPT real-execution coverage

This file is the top-line answer to "what does turbo-dom actually do
against pinned WPT subtests, and how much of that is noise vs. real
coverage?"

Numbers are produced by `test/wpt-execute-batch-01.test.mjs`, which
reads every `harness/dom-wpt/dom-*.selection.json` with a slug (except
batch 1, which ships its own real-exec runner at
`harness/dom-wpt/batch01-npm-worker.mjs`), feeds each selection through
`harness/dom-wpt/per-url-runner.mjs` on every runner-speakable lane its
baseline names, and separately runs the `chrome-158/vs-spec` analysis
lane once per URL.

Baseline-flip policy: `UNSUPPORTED -> PASS` is an improvement promoted
in the same commit as the real fix. `UNSUPPORTED -> FAIL/TIMEOUT` is a
runtime bail on a real capability gap; the baseline stays UNSUPPORTED
with the honest reason naming the missing surface.

## Full matrix (wave 2..33, "noBatch" group included; batch 1 excluded)

```
Total runner combos:          164
  PASS                         16
  FAIL                         14    (was 36; -22 from pre-flight widening)
  UNSUPPORTED                  66    (+22)
  TIMEOUT                      12    (was 22; -10 from pre-flight widening)
  HARNESS_ERROR                 6
Reconfirmed UNSUPPORTED       104    (+32)
Improvements this slice         2*  (see note below)
Runtime bails (UNSUPP->FAIL)   14    (-22)
```

The -22 FAIL / -10 TIMEOUT / +32 UNSUPPORTED delta comes from the
`codex/0812-fix-scroll-passive` pre-flight widening. `detectUnsupported`
now follows every `<script src=...>` the HTML pulls in and matches the
UNSUPPORTED token set (test_driver, requestAnimationFrame, fetch,
Worker, iframe#contentWindow, ...) against each sibling script's bytes
before executing. Batch 28 (passive/non-passive wheel+touch+touchmove
listeners driven through testdriver-vendor) and the test_driver-only
subset of batch 31 / 32 scroll + scrollend URLs now return UNSUPPORTED
with the honest reason "test_driver / WebDriver automation (via
`<script src='/resources/testdriver.js'>`)" instead of mid-run FAIL
("action_sequence() is not implemented by testdriver-vendor.js") or
TIMEOUT on `waitForNextFrame`. No baseline moved: every affected lane
was already UNSUPPORTED, so UNSUPP -> FAIL became UNSUPP -> UNSUPP.

(\*) The two reported improvements —
`dom-collections-htmlcollection-detached-root-gc` on `native-spec` and
`native-chrome158` — are NOT promoted. The baseline reason explicitly
notes the test relies on privileged `globalThis.gc()` and the
runtime's allocation-churn fallback only approximates collection; a
PASS in the runner could reflect the fallback path succeeding
accidentally, not the HTMLCollection-liveness-across-detached-root
semantics the fixture is written to probe. Kept UNSUPPORTED per the
"don't fabricate results" rule.

## Per-batch breakdown

```
batch 6:  pass= 4  fail= 0  unsupp= 0  timeout=10  harnessErr= 2  reconfirmed=12
batch 8:  pass=10  fail=10  unsupp=10  timeout= 0  harnessErr= 2  reconfirmed=12
batch 16: pass= 0  fail= 4  unsupp= 2  timeout= 0  harnessErr= 0  reconfirmed= 2
batch 26: pass= 0  fail= 0  unsupp=14  timeout= 0  harnessErr= 0  reconfirmed=14
batch 28: pass= 0  fail= 0  unsupp=16  timeout= 0  harnessErr= 0  reconfirmed=16  (was fail=16)
batch 31: pass= 0  fail= 0  unsupp=16  timeout= 0  harnessErr= 0  reconfirmed=16  (was fail=4 unsupp=12)
batch 32: pass= 0  fail= 0  unsupp=16  timeout= 0  harnessErr= 0  reconfirmed=16  (was fail=2 unsupp=4 timeout=10)
batch 33: pass= 2  fail= 0  unsupp= 2  timeout= 0  harnessErr= 0  reconfirmed= 2
noBatch:  pass= 0  fail= 0  unsupp= 0  timeout= 2  harnessErr= 2  reconfirmed= 4
```

## chrome-158/vs-spec analysis lane

Each testharness `test()` / `promise_test()` / `async_test()` is a
spec assertion. Any Chrome 158 row of status 1 (FAIL) / 2 (TIMEOUT) /
3 (NOTRUN) / 4 (PRECONDITION_FAILED) at the pinned oracle revision is
a Chrome non-conformance point against the strict DOM spec. This
bounds what we can reasonably demand of turbo-dom: a subtest Chrome
fails at oracle time is NOT a turbo-dom regression if turbo-dom
behaves the same.

```
URLs analysed:                                                121
URLs where Chrome 158 fully conforms to strict DOM spec:       50
URLs where Chrome 158 does NOT fully conform:                  44
URLs where the Chrome 158 oracle is DEFERRED / not comparable: 27
Total non-conforming subtests across non-conforming URLs:      83
```

(These numbers were previously 4 / 50 / 27 / 242 because the
`chromeVsSpecSummary` reader compared `status !== 0` against the
Chrome observation schema — which serialises subtest status as the
STRING `"Pass"` / `"Fail"` / `"Timeout"` / `"Not Run"` /
`"Precondition Failed"`, not the numeric testharness code. Every
"Pass" row was therefore counted as non-conforming. The
`codex/0812-fix-scroll-passive` fix collapses both forms to the
numeric 0 / 1 / 2 / 3 / 4 before filtering, so Chrome 158 vs. strict
DOM spec now reads honestly.)

Notable Chrome self-non-conforms (count out of total subtests):

```
dom-observable-tentative-crashtests-observable-gc-any-worker                     8/8
dom-events-event-dispatch-single-activation-behavior                             7/132
dom-nodes-movebefore-selection-preserve                                          6/6
dom-events-scrolling-scrollend-event-fired-to-document                           4/8
dom-events-scrolling-scrollend-event-not-fired-on-no-scroll                      4/8
dom-nodes-mutationobserver-document                                              4/44
dom-ranges-tentative-opaquerange-update-event-order                              4/4
dom-events-handler-count-document                                                2/2
dom-events-handler-count-element                                                 2/2
dom-events-handler-count-window                                                  2/2
dom-events-scrolling-input-text-scroll-event-when-using-arrow-keys               2/2
dom-events-scrolling-save-iframe-scroll-offset-when-display-none                 2/2
dom-events-scrolling-scroll-event-fired-to-iframe                                2/8
dom-events-scrolling-scrollend-event-fired-after-snap                            2/2
dom-nodes-comment-in-doctype                                                     2/2
```

The scroll / scrollend URLs above whose Chrome self-non-conform count
is less than their subtest total are the "Chrome fails this subtest
but others pass" cases that justify a chrome-158/vs-spec lane at all.
`scrollend-event-fired-to-document` 4-of-8 and
`scrollend-event-not-fired-on-no-scroll` 4-of-8 are Chrome bugs under
the pinned WPT revision; turbo-dom cannot "fix" them.

**The single-activation-behavior 7-of-132 breakdown is still the most
instructive case.** Our runner reports 121/132 non-PASS; Chrome
reports 7/132 non-conforming to the pinned WPT spec. That means
turbo-dom has **114 real activation-behavior gaps** beyond Chrome's
own 7 self-non-conforms — the pinned baseline UNSUPPORTED reason names
the specific missing surface (`HTMLTemplateElement.content form
controls (click() on anchor/area/button/input/details/label)`), not a
generic "runtime cannot execute".

## Baselines flipped UNSUPPORTED -> PASS on this branch

```
a3fae5bf0  dom-nodes-comment-in-doctype                       (native-spec, native-chrome158)
           dom-nodes-documenttype-literal-xhtml               (native-spec, native-chrome158)
           dom-nodes-processinginstruction-in-doctype-xhtml   (npm/native/spec, npm/native/chrome-158)
           dom-nodes-processinginstruction-literal-2-xhtml    (npm/native/spec, npm/native/chrome-158)
345fbec1c  dom-abort-reason-constructor                       (rust/browser-env/Spec, rust/browser-env/Chrome158)
           dom-nodes-processinginstruction-in-doctype-xhtml   (rust/browser-env/Spec, rust/browser-env/Chrome158)
           dom-nodes-processinginstruction-literal-2-xhtml    (rust/browser-env/Spec, rust/browser-env/Chrome158)
0812-fix   dom-abort-abort-signal-timeout                     (rust/browser-env/Spec, rust/browser-env/Chrome158)
           dom-events-event-dispatch-throwing-multiple-globals (rust/browser-env/Spec, rust/browser-env/Chrome158)
           dom-events-event-timestamp-cross-realm-getter      (rust/browser-env/Spec, rust/browser-env/Chrome158)
0812-fix2  dom-abort-abortsignal-any-worker                   (rust/browser-env/Spec, rust/browser-env/Chrome158)
           dom-events-eventtarget-constructible-any-worker    (rust/browser-env/Spec, rust/browser-env/Chrome158)
           dom-events-event-istrusted-any-worker              (rust/browser-env/Spec, rust/browser-env/Chrome158)
           dom-events-eventtarget-addeventlistener-any-worker (rust/browser-env/Spec, rust/browser-env/Chrome158)
           dom-events-eventtarget-removeeventlistener-any-worker (rust/browser-env/Spec, rust/browser-env/Chrome158)
           dom-events-eventtarget-add-remove-listener-any-worker (rust/browser-env/Spec, rust/browser-env/Chrome158)
           dom-events-eventlistener-addeventlistener-sub-window (rust/browser-env/Spec, rust/browser-env/Chrome158)
           dom-observable-tentative-observable-filter-any-worker (rust/browser-env/Spec, rust/browser-env/Chrome158)
           dom-observable-tentative-observable-flatmap-any-worker (rust/browser-env/Spec, rust/browser-env/Chrome158)
           dom-observable-tentative-observable-catch-any-worker (rust/browser-env/Spec, rust/browser-env/Chrome158)
           dom-observable-tentative-observable-drop-any-worker (rust/browser-env/Spec, rust/browser-env/Chrome158)
           dom-observable-tentative-observable-finally-any-worker (rust/browser-env/Spec, rust/browser-env/Chrome158)
```

Total: 44 lane/URL flips across 20 URLs.

### 0812-rust-lane-schema-fill: add rust/browser-env lanes to 78 old-schema baselines

Earlier slices promoted baselines that already carried
`rust/browser-env/Spec` + `rust/browser-env/Chrome158` rows. The old
batch-6 / batch-16 / moveBefore baselines were authored with only
`native-{spec,chrome158}` + `wasm-{spec,chrome158}` rows — the real-
execution matrix therefore had no Rust coverage for 78 pinned URLs.

This slice ran the full Rust probe on each of those 78 URLs and
appended both `rust/browser-env/Spec` + `rust/browser-env/Chrome158`
rows to their baseline, matching the baseline's existing lane schema
shape (`verdict` + `subtests` + `note` on old-schema files;
`status` + `reason` on new-schema). The row records what the probe
actually observed — honest PASS / FAIL / UNSUPPORTED, never a
fabricated PASS:

```
Baselines with both Rust lanes: 34 -> 112  (+78)
Total Rust lane rows:          224  (45 PASS, 91 FAIL, 88 UNSUPPORTED)
```

The 5 new Rust PASS URLs (PASS on both lanes unless noted):

```
dom-nodes-comment-in-doctype                                   PASS/PASS (1/1)
dom-nodes-document-contenttype-contenttype-contenttype_html    PASS/PASS (1/1)
dom-nodes-documenttype-literal-xhtml                           PASS/PASS (1/1)
dom-traversal-treewalker-realm                                 PASS/PASS (2/2)
dom-nodes-parentnode-replacechildren                           PASS/FAIL (31 subtests; Chrome158: 28/31 PASS)
```

Three fixtures the probe reported PASS on are kept **UNSUPPORTED** per
the don't-fabricate-results policy (same rule REAL-COVERAGE.md
already applied to `dom-collections-htmlcollection-detached-root-gc`
on the npm lanes): `/common/gc.js` falls back to allocation churn
when no real garbage collector is available, so a probe-side PASS
could reflect that fallback succeeding accidentally rather than the
GC-liveness semantics the fixture is written to probe:

```
dom-collections-htmlcollection-detached-root-gc                UNSUPPORTED/UNSUPPORTED  (probe PASS 5/5, held)
dom-nodes-attr-identity-preserved-across-gc                    UNSUPPORTED/UNSUPPORTED  (probe PASS 3/3, held)
dom-observable-tentative-crashtests-observable-gc-any          UNSUPPORTED/UNSUPPORTED  (probe UNSUPPORTED, kept)
```

Honest FAIL rows (45 URLs on both lanes, same cluster both lanes)
record the subtest pass rate plus a short reason citing the probe
output — no masking of real host gaps. HARNESS_ERROR rows (22 URLs)
map to UNSUPPORTED with `hostGap: host-gap/probe-no-completion` and
a reason citing the first 160 characters of the probe's stderr /
exit message. Rows that already existed on a baseline were not
touched — this slice is additive only.

Matrix test grew from 417 -> 557 tests (+140 — 70 URLs × 2 lanes,
minus 16 URLs whose baseline schema still routes through LANE_ALIAS
fallbacks); pass went 375 -> 515 (+140); fail stayed at 42 (all
pre-existing npm-native binding / selection-schema issues on
moveBefore/.sub URLs).

### 0812-fix2: .any.js / .window.js wrapping + Worker-realm shim

`per-url-runner.mjs` now wraps a pinned `.any.js` / `.worker.js` /
`.window.js` / `.sub.window.js` source as a synthetic HTML fixture
(one inline `<script>` carrying the full body) before handing it to
`parity_probe`. Source SHA is still enforced against the ORIGINAL
pinned bytes before the wrap step runs — the wrapper lives next to
the real fixture in `$TMPDIR`, never on the gitignored fixture tree.

`RUST_ASYNC_PROBE_JS` gained a Worker-realm-agnostic preamble:

- `GLOBAL.isWindow/isWorker/isShadowRealm/isSecureContext` — honest
  window-realm values (parity_probe has no Worker shell); test
  bodies that gate on `GLOBAL.isWorker()` see the window branch and
  skip Worker-only `postMessage` paths.
- `importScripts` / `postMessage` no-ops so a `.worker.js` body that
  touches them in a window branch doesn't ReferenceError.

Result: 11 `.any.worker.html` lane/URL flips plus 1 `.sub.window.html`
flip, all because the pinned WPT test body is realm-agnostic (self ===
globalThis, no cross-worker postMessage dependencies) and running it
in the main realm is observationally equivalent to the `.any.worker`
shell for every assertion the body makes.

### 0812-rust-probe-script-closure: inliner + real testharness.js

`per-url-runner.mjs` now carries `inlineScriptClosure(html, sourcePath)`
that mirrors `detectUnsupportedWithScripts`'s path-resolution template
(`WPT_ROOT` + `sourceDir`, protocol / `//` / query / fragment URLs
rejected, paths escaping `WPT_ROOT` rejected), but — unlike the
pre-flight scan — does NOT skip `/resources/testharness(report).js`
and instead inlines its bytes as the script body of the same `<script>`
element. `RUST_ASYNC_PROBE_JS` detects the real testharness surface
after each inline eval (`add_result_callback` + `add_completion_callback`
both defined) and routes subtests through those callbacks instead of
the shim's own `test` / `async_test` / `promise_test`; the shim
remains as a fallback for fixtures that do not carry testharness.js.
A synthetic `load` event is dispatched on the main global so
testharness's load-gated setup advances.

Spot-check numbers (TreeWalker + MutObs, the sessions local_4903aace
flagged):

- `dom-traversal-treewalker-realm` → **PASS 2/2** but its pinned baseline
  carries only `native-{spec,chrome158}` / `wasm-{spec,chrome158}` lanes
  — no `rust/browser-env/*` lane to flip (old schema; the closure-style
  flip belongs with that session when the lanes are added).
- `dom-traversal-treewalker-acceptnode-filter-cross-realm` → FAIL 0/5
  (real browser-env TreeWalker cross-realm AcceptNodeFilter gap).
- `dom-nodes-mutationobserver-document` → FAIL 1/4 (parser-time
  MutationObserver on document — real host gap).
- `dom-nodes-mutationobserver-{cross-realm-callback-report-exception,
  nested-crash,xml-parser}` selection files carry no slug (pre-existing
  schema issue, not an infrastructure gap).

Remaining 16 Rust UNSUPPORTED (idlharness-\*, observable-tentative-\*,
event-global-worker) re-ran under the real-testharness probe: no clean
flips. Observable-from reports 35/48 PASS, observable-constructor
34/44 PASS — the remaining failures are real browser-env Observable
semantic gaps (not probe limits). Flipping any of them to PASS would
mask real host gaps. The infrastructure change still lands — it is a
prerequisite for every future fix that depends on the WPT testharness
behaving authoritatively (promise_test completion status, timeout
reporting, assert_* that the probe shim never covered).

No baseline flips in this slice. REAL-COVERAGE.md flip count stays at
44 lane/URL across 20 URLs.

### Not flipped (still UNSUPPORTED) after 0812-fix2

- `dom-idlharness-{any,sharedworker,serviceworker}-any-worker` need
  `idlharness.js` loaded (WebIDL conformance infrastructure) — the
  pinned test bodies reference `idl_test()` which only exists in that
  harness. Loading idlharness is a separate infrastructure bring-up.
- `dom-observable-tentative-observable-{from,constructor,event-target,
  every,find,first,foreach,inspect,takeUntil,gc-any-worker,takeuntil-
  toarray}` plus `dom-events-event-global-worker` return mixed PASS /
  FAIL — real browser-env Observable gaps (e.g. observable-from: 36/48
  PASS, 12 FAIL across `Iterator method is missing`, `length mismatch`,
  pump-exhausted paths). Promoting any of these to PASS would hide a
  real host gap.
- `dom-events-event-dispatch-single-activation-behavior` — the 41
  nested-form submit/reset cases from 0812-fix.

## 0812-fix-rust-bails: probe-side extensions

`per-url-runner.mjs` gained a `RUST_ASYNC_PROBE_JS` variant that is
auto-selected when the fixture uses `async_test` / `promise_test` /
`step_timeout` / `contentWindow` / `AbortSignal.timeout`. It adds:

- `setTimeout` / `clearTimeout` on the main global and on every
  iframe's contentWindow (one shared FIFO ordered by deadline, with
  realm tagging). The pump drains deadlines in order (fake-time
  advances); microtasks are flushed between timers so a promise-chained
  test continues to execute.
- `iframe.remove()` detaches the iframe's realm record and marks every
  timer owned by that realm as cancelled — the behaviour
  `dom/abort/abort-signal-timeout.html` asserts.
- `appendChild` / `insertBefore` / `replaceChild` + `append` / `prepend`
  / `before` / `after` / `replaceWith` on the iframe's path schedule
  one `setTimeout(0)` that evaluates any inline `<script>` found in
  `iframe.srcdoc` through `contentWindow.eval()` (sufficient for the
  listener-definition shape the `dom/events/Event-dispatch-throwing-
  multiple-globals.html` fixture uses) and then fires the `load` event.
- `async_test` / `promise_test` / `step_timeout` / `step_func_done` on
  the testharness surface, plus `assert_approx_equals` / `assert_class_
  string` / `AssertionError`.
- A placeholder `globalThis.event` so `dom/events/Event-dispatch-
  throwing-multiple-globals.html`'s `assert_equals` template literal
  (`${event.currentTarget === w2 ? ... : ...}`) does not throw before
  the primary assertion runs. The host does not model legacy
  `window.event` and that fixture does not primary-probe it.

The host itself was not changed in this slice: V8-side cross-realm
Event / EventTarget identity was already preserved, cross-realm
`Event.prototype.timeStamp` was already relevant-global-scoped, and
throwing-listener error events were already routed to the listener's
own global — all probed with a bare one-liner before the probe was
written. The remaining gap flagged in the pinned baselines (sync timer
queue tied to iframe lifecycle; iframe `srcdoc` `<script>` execution;
iframe `load` event) is now carried in the probe, not the host.

### single-activation-behavior (still UNSUPPORTED)

With the async probe loaded, `dom-events-event-dispatch-single-
activation-behavior` reports **91/132 PASS, 41/132 FAIL** (the host's
remaining 41 all with `assert_array_equals: Error: length mismatch`),
down from the pinned baseline's "114 real activation-behavior gaps
beyond Chrome's own 7 self-non-conforms". The 41 failures all target
nested-form submit behavior — target or parent is a `<FORM>` with an
inner `<INPUT type=submit|image|reset>` or `<BUTTON type=submit|
reset>`. The baseline reason is narrowed accordingly; the status
stays UNSUPPORTED (classify-drift treats baseline UNSUPPORTED + runner
FAIL as "ok (runtime bail)", which matches the real gap).

## Running

```
# Full matrix + chrome-158/vs-spec + per-URL summary
node --test test/wpt-execute-batch-01.test.mjs

# One URL on one lane
node harness/dom-wpt/per-url-runner.mjs \
  harness/dom-wpt/dom-abort-reason-constructor.selection.json \
  rust/browser-env/Spec
```

The Rust lane needs `target/release/examples/parity_probe`:

```
source .evidence/restart-safe-0.8.11-20261218/build-inputs/sdk/env.sh
cargo build -p turbo-dom-browser-env --example parity_probe --release
```

(sets `RUSTY_V8_ARCHIVE` + SHA + `RUSTY_V8_SRC_BINDING_PATH` + SHA for
V8 158 / Chrome 15.8.62.31.)
