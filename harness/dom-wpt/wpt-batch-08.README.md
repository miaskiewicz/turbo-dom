# WPT batch 8 — flat per-URL files

Pin: WPT revision `e4262470e942d456c363f674c6b5eec749845aca`.

## Layout (per-URL, flat under `harness/dom-wpt/`)

For each URL in `wpt-batch-08.suite.json` the batch ships four files
named by the URL's canonical slug (WPT path, leading `/` dropped, `/` and
`.` turned into `-`, trailing `-html` dropped, lowercased):

- `<slug>.selection.json` — URL, pinned source path + git blob + SHA256,
  host group, MIME, XML-parser flag, audited assertions, host-capability
  needs, resources list, the 7 lanes.
- `<slug>.baseline.json` — per-lane status this run (PASS / FAIL /
  UNSUPPORTED / DEFERRED), reason per lane, drift policy.
- `<slug>.chrome.json` — Chrome 158 testharness capture for this URL
  (CAPTURED result + console log + page errors, DEFERRED reason when the
  URL needs an unsupported host, or ERROR with stack).
- `<slug>.test.mjs` — self-consistency gate (asserts URL identity,
  reverifies git blob + SHA256 of the pinned bytes on disk, checks that
  baseline has all 7 lanes with non-empty reasons, confirms chrome.json
  status is in {CAPTURED, DEFERRED, ERROR}).

Shared bytes:

- `wpt-resources/` — raw WPT source bytes at the pinned revision, kept
  verbatim (source tree + testharness.js + testharnessreport.js +
  common/blank.html).
- `wpt-batch-08.suite.json` — the batch index.
- `wpt-batch-08-chrome158.json` — the combined Chrome 158 oracle
  manifest captured by `scripts/wpt-batch-08-chrome-control.mjs`.

## Chrome 158 oracle

Probe: `scripts/wpt-batch-08-chrome-control.mjs`, registered in
`scripts/agent/chrome-oracle-probes.json`. It stands up a loopback HTTP
server rooted at `wpt-resources/` and drives Chrome 158.0.8127.88 (the
repo's pinned Chrome oracle) via Playwright-core to capture each URL's
testharness JSON report. Chrome binary SHA256:
`61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`.

Recapture:

```
CHROME_EXECUTABLE=".../Google Chrome for Testing" \
PLAYWRIGHT_CORE=/path/to/node_modules/playwright-core \
node scripts/wpt-batch-08-chrome-control.mjs --chrome "$CHROME_EXECUTABLE" \
  --out harness/dom-wpt/wpt-batch-08-chrome158.json

python3 scripts/wpt-batch-08-emit.py
```

The `scripts/wpt-batch-08-emit.py` emitter projects the combined
manifest into per-URL `<slug>.chrome.json` + `<slug>.baseline.json`.

## Baseline semantics

PASS stays PASS. UNSUPPORTED / DEFERRED must not regress to FAIL
silently. An improvement (UNSUPPORTED → PASS, DEFERRED → PASS) updates
the baseline in the SAME commit as the fix. FAIL stays FAIL unless
baseline is updated with the fix.
