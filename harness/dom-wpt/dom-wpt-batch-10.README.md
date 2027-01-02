# DOM WPT batch 10 — permanent regression gates

Eight URLs from PLAN.json batches[9] (WPT rev `e4262470e942d456c363f674c6b5eec749845aca`). Canonical flat
layout at the root of `harness/dom-wpt/`, mirroring the `dom-401.*` and
`dom-next50.*` filename-prefix pattern established by the
`refactor(dom-wpt): flatten suites/...` commit at `748222767`.

## Per-URL files

For each URL slug (lowercased, leading `/` dropped, `/` -> `-`, `.html`
dropped, remaining `.` -> `-`), four files live at
`harness/dom-wpt/<slug>.*`:

- `<slug>.test.mjs` — `node --test` regression gate (hooks into
  `harness/dom-wpt/*.test.mjs`, which is already how existing harness
  tests run, e.g. `next50-selection.test.mjs`).
- `<slug>.selection.json` — pinned minimum resource closure with
  `sha256` / `gitBlob` / `bytes` per path.
- `<slug>.baseline.json` — per-lane expected status/reason for the six
  execution lanes: `npm/{native,wasm}/{spec,chrome-158}` and
  `rust/browser-env/{spec,chrome-158}`.
- `<slug>.chrome.json` — pinned Chrome 158.0.8127.88 oracle captured
  by `scripts/<slug>-chrome-control.mjs` through
  `scripts/agent/record-chrome-control.sh` (per-probe hashes in
  `scripts/agent/chrome-oracle-probes.json`; shared runner at
  `scripts/dom-wpt-shared-oracle.mjs`).

Shared pinned WPT bytes live at `harness/dom-wpt/wpt-resources/` — one
tree reused across every batch, matching the committed-in-tree model
dom-401's `dom-401.resources.json` already uses.

## URLs covered

- `/dom/events/event-listener-not-fully-active-navigated.html` -> `dom-events-event-listener-not-fully-active-navigated`
  - Chrome 158 subtests: 3, rollup {'1': 3}
- `/dom/events/event-listener-not-fully-active-target.html` -> `dom-events-event-listener-not-fully-active-target`
  - Chrome 158 subtests: 16, rollup {'0': 14, '1': 2}
- `/dom/nodes/Document-URL.html` -> `dom-nodes-document-url`
  - Chrome 158 subtests: 1, rollup {'0': 1}
- `/dom/nodes/Document-base-url-not-live.window.html` -> `dom-nodes-document-base-url-not-live-window`
  - Chrome 158 subtests: 2, rollup {'1': 2}
- `/dom/nodes/Document-characterSet-normalization-1.html` -> `dom-nodes-document-characterset-normalization-1`
  - Chrome 158 subtests: 315, rollup {'0': 18, '1': 297}
- `/dom/nodes/Document-characterSet-normalization-2.html` -> `dom-nodes-document-characterset-normalization-2`
  - Chrome 158 subtests: 339, rollup {'1': 339}
- `/dom/nodes/Document-cloneNode-about-base-url-relative.window.html` -> `dom-nodes-document-clonenode-about-base-url-relative-window`
  - Chrome 158 subtests: 4, rollup {'1': 4}
- `/dom/nodes/Document-cloneNode-about-base-url.window.html` -> `dom-nodes-document-clonenode-about-base-url-window`
  - Chrome 158 subtests: 5, rollup {'1': 5}

## Chrome 158 oracle substitute

`scripts/dom-wpt-shared-oracle.mjs` is a minimum wpt-serve substitute over a
local loopback server: serves pinned bytes verbatim, generates `.window.html`
wrappers for `.window.js` tests, implements `/common/redirect.py` as a 302+
Location handler, and stubs `/dom/nodes/encoding.py` as HTML with
`<meta charset=label>`. Where it differs from a real wpt-serve, the gap is
recorded in each `chrome.json` under `wptServeSubstituteCaveat`. Two paths
are known closure gaps at the handoff pin:
`dom/events/resources/not-fully-active-frame.html` and
`dom/nodes/encoding.py` (wpt-serve handler bytes). The Chrome 158 oracle
captures what Chrome reports against the substitute — the handoff plan's
own preExecutionGates call out that promoting any of these UNSUPPORTED
lanes to a real PASS requires a full wpt-serve at the pin, which this gate
honestly records as the current substrate.

## Lane semantics

Every lane on every URL is pinned to `UNSUPPORTED` with a per-lane reason
tied to a specific runtime surface gap (`src/runtime` has no iframe
contentWindow/contentDocument realm; `crates/turbo-dom-browser-env` has no
`is fully active` invariant and no HTTP / wpt-serve integration).

Regression gate: a drift (UNSUPPORTED → PASS or UNSUPPORTED → FAIL) fails
`npm test`. To promote a lane, ship the runtime capability and flip its
status in the same commit.

Run-ephemeral lane logs go under `target/wpt-runs/<slug>/<lane>.log`
(gitignored); no lane is actuated for batch 10 because every lane is
UNSUPPORTED by runtime surface.
