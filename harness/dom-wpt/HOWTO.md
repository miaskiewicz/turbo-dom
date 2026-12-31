# Running turbo-dom WPT tests

This repo runs Web Platform Tests against turbo-dom's npm JS runtime and
`turbo-dom-browser-env` V8 host, in two conformance modes — Chrome 158 and
strict DOM spec — and compares every subtest against a pinned Chrome 158
oracle.

Two harness generations live side-by-side:

- **Per-URL real-exec adapter** — `harness/dom-wpt/per-url-runner.mjs` +
  `test/wpt-execute-batch-01.test.mjs`. Flat per-URL schema at
  `harness/dom-wpt/<slug>.{selection,baseline,chrome,test.mjs}`. The only
  one you need for the ~290 per-URL baselines added v0.8.12+.
- **Aggregated battery** — `harness/dom-wpt/battery-run.mjs` +
  `release-suite.mjs` driving the frozen `dom-401` (401 variants) and
  `dom-next50` (50 variants) selections. Used for release regression
  evidence against the historical measurement.

Both share the same four real-exec lanes:

| lane | engine | conformance | runner |
|---|---|---|---|
| `npm/native/spec` | `createEnvironment` (native parser addon) | strict DOM | `vm.runInContext` through `per-url-runner.mjs` or `battery-run.mjs` |
| `npm/native/chrome-158` | same engine | Chrome 158 compat flag | same |
| `rust/browser-env/Spec` | `turbo-dom-browser-env` on V8 158 | strict DOM | `target/release/examples/parity_probe --wpt-html <fixture>` |
| `rust/browser-env/Chrome158` | same host | Chrome 158 compat env | same with `TURBO_DOM_WPT_CONFORMANCE=chrome TURBO_DOM_WPT_CHROME_VERSION=158` |

A fifth **analysis lane** (`chrome-158/vs-spec`) reads each
`<slug>.chrome.json` and reports which Chrome 158 subtests non-conform to
strict DOM spec, so turbo-dom isn't blamed for Chrome's own gaps.

## One-time setup

```bash
# 1. Pin the Rust toolchain + build the V8 158 SDK env
rustup toolchain install 1.98.0
source .evidence/restart-safe-0.8.11-20261218/build-inputs/sdk/env.sh

# 2. Build the Rust lane probe (~2min; needs the V8 158 SDK env above)
cargo build -p turbo-dom-browser-env --example parity_probe --release

# 3. Clone the pinned WPT revision (needed only for the dom-401 + dom-next50
#    aggregated batteries; the per-URL adapter already has a trimmed
#    harness/dom-wpt/wpt-resources/ subset in-tree)
mkdir -p .evidence/release-0.8.12/wpt-full
cd .evidence/release-0.8.12/wpt-full
git init -q && git remote add origin https://github.com/web-platform-tests/wpt.git
git fetch --depth 1 origin e4262470e942d456c363f674c6b5eec749845aca
git checkout FETCH_HEAD
cd ../../..
export WPT_ROOT="$(pwd)/.evidence/release-0.8.12/wpt-full"

# 4. Build the npm native parser addon
npm run build
```

The V8 158 SDK env (`RUSTY_V8_ARCHIVE` + hashes + `RUSTY_V8_SRC_BINDING_PATH`)
is pre-staged under `.evidence/restart-safe-0.8.11-20261218/build-inputs/sdk/`
(gitignored). To regenerate it from the published crate, run
`python3 scripts/prepare-generated.py --download`.

## Run per-URL battery (the primary gate)

```bash
# Every per-URL baseline × all 5 lanes
node --test test/wpt-execute-batch-01.test.mjs

# One URL, one lane
node harness/dom-wpt/per-url-runner.mjs \
  harness/dom-wpt/dom-abort-reason-constructor.selection.json \
  rust/browser-env/Chrome158

# Available lane ids:
#   npm/native/spec           npm-native-spec     native-spec
#   npm/native/chrome-158     npm-native-chrome-158
#   rust/browser-env/Spec     rust-browser-env-spec
#   rust/browser-env/Chrome158 rust-browser-env-chrome-158
#   chrome-158/vs-spec        (read-only analysis — no runtime)
```

Each `<slug>.test.mjs` asserts real-exec output matches the recorded baseline
and refuses silent drift. If `parity_probe` is absent, Rust lanes return
`UNSUPPORTED` and the test no-ops (CI-safe without the V8 158 SDK on every
runner).

## Run the dom-401 + dom-next50 aggregated battery

```bash
# Pins used by battery-run.mjs
export CHROME_EXECUTABLE="/Users/grzegorz/github-flux/turbo-dom/.evidence/release-0.8.12/chrome158/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing"
export PLAYWRIGHT_CORE=/Users/grzegorz/github-flux/payroll-app/node_modules/playwright-core
export PARITY_PROBE="$(pwd)/target/release/examples/parity_probe"

# Chrome 158 oracle lane (needs --chrome + --playwright)
node harness/dom-wpt/battery-run.mjs \
  --execute --wpt "$WPT_ROOT" --engine chrome \
  --chrome "$CHROME_EXECUTABLE" --playwright "$PLAYWRIGHT_CORE" \
  --scope dom --journal /tmp/dom-401-chrome.ndjson

# Rust browser-env, both conformance modes (needs --probe = parity_probe path)
node harness/dom-wpt/battery-run.mjs \
  --execute --wpt "$WPT_ROOT" --engine browserEnv --probe "$PARITY_PROBE" \
  --dom-conformance chrome --chrome-version 158 \
  --scope dom --journal /tmp/dom-401-rust-chrome.ndjson

node harness/dom-wpt/battery-run.mjs \
  --execute --wpt "$WPT_ROOT" --engine browserEnv --probe "$PARITY_PROBE" \
  --dom-conformance spec \
  --scope dom --journal /tmp/dom-401-rust-spec.ndjson

# npm native, both conformance modes
node harness/dom-wpt/battery-run.mjs \
  --execute --wpt "$WPT_ROOT" --engine npm \
  --dom-conformance chrome --chrome-version 158 \
  --scope dom --journal /tmp/dom-401-npm-chrome.ndjson

node harness/dom-wpt/battery-run.mjs \
  --execute --wpt "$WPT_ROOT" --engine npm \
  --dom-conformance spec \
  --scope dom --journal /tmp/dom-401-npm-spec.ndjson
```

Each run writes an `ndjson` journal with per-variant outcomes. Summarize
with `node harness/dom-wpt/summarize-journal.mjs <path>` (if present) or
`jq`.

## Add a new per-URL slug

```bash
# 1. Capture the Chrome 158 oracle
scripts/agent/record-chrome-control.sh <probe-short-name> <out.json>
# (registers the probe in scripts/agent/chrome-oracle-probes.json)

# 2. Create the four canonical files:
#    harness/dom-wpt/<slug>.selection.json  — URL, pinned rev, resources map
#    harness/dom-wpt/<slug>.baseline.json   — recorded per-lane verdicts
#    harness/dom-wpt/<slug>.chrome.json     — Chrome 158 oracle rows
#    harness/dom-wpt/<slug>.test.mjs        — invokes runPerUrlSelection on every lane

# 3. Add the fixture bytes under harness/dom-wpt/wpt-resources/<url-path>
#    with its pinned sha256 in selection.json

# 4. Verify
node --test harness/dom-wpt/<slug>.test.mjs
```

## Coverage summary

`harness/dom-wpt/REAL-COVERAGE.md` tracks the running per-lane
PASS/FAIL/UNSUPPORTED/TIMEOUT/HARNESS_ERROR counts across all slugs plus
the Chrome-vs-spec analysis.

## Release-gate bar

- Rust lanes (`rust/browser-env/{Spec,Chrome158}`): **100% PASS** or honest
  `UNSUPPORTED` with a specific missing-surface `hostGap` reason
- NPM lanes (`npm/native/{spec,chrome-158}`): **≥90% PASS** or honest
  `UNSUPPORTED`
- No `#[ignore]` on a real-exec test without a filed v0.9.0+ issue
- No baseline marked PASS unless the runner actually reports every subtest
  `status === 0 && complete.status === 0`

## Environment pins (reproducibility)

| pin | source |
|---|---|
| WPT revision | `e4262470e942d456c363f674c6b5eec749845aca` (checked in `harness/dom-wpt/official-manifest.mjs`) |
| Chrome 158 for Testing | `.evidence/release-0.8.12/chrome158/chrome-mac-arm64/.../Google Chrome for Testing.app/...`, sha `61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97` |
| V8 158 / Chrome 15.8.62.31 | `.evidence/restart-safe-0.8.11-20261218/build-inputs/sdk/librusty_v8.a` + `src_binding.rs` |
| playwright-core | `/Users/grzegorz/github-flux/payroll-app/node_modules/playwright-core` (for Chrome 158 oracle capture) |
| Rust toolchain | 1.98.0 (CI pin) / MSRV 1.89 |
| Node | ≥24 |

All pins are gitignored under `.evidence/` so a fresh clone must re-download
them via `python3 scripts/prepare-generated.py --download` + the WPT clone
in step 3 above.
