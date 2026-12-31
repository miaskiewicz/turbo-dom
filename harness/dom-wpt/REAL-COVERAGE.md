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
```

Total: 14 lane/URL flips across 5 URLs.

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
