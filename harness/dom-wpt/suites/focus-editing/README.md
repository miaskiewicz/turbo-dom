# Focus and editing WPT additions (v0.8.12)

Two unchanged upstream HTML test files add 25 subtests at WPT revision
`e4262470e942d456c363f674c6b5eec749845aca`. Their Git blob and SHA-256 pins,
including the real WPT testharness resources, are in `resources.json`.
These are HTML/Selectors checks. They do not increase the DOM-only 833-variant
inventory or replace the existing 451-case DOM selection.

Run from the repository root, pointing `--wpt` at a checkout or extracted copy
of the exact pinned resources:

```sh
node harness/dom-wpt/focus-editing-run.mjs --wpt /path/to/wpt \
  --engine npm --mode chrome --out /fresh/npm-chrome.json
node harness/dom-wpt/focus-editing-run.mjs --wpt /path/to/wpt \
  --engine npm --mode spec --out /fresh/npm-spec.json
node harness/dom-wpt/focus-editing-run.mjs --wpt /path/to/wpt \
  --engine browserEnv --mode chrome --probe /path/to/parity_probe \
  --out /fresh/rust-chrome.json
node harness/dom-wpt/focus-editing-run.mjs --wpt /path/to/wpt \
  --engine browserEnv --mode spec --probe /path/to/parity_probe \
  --out /fresh/rust-spec.json
node harness/dom-wpt/focus-editing-run.mjs --wpt /path/to/wpt \
  --engine chrome --mode chrome --chrome /path/to/pinned/chrome \
  --playwright /path/to/playwright-core --out /fresh/chrome-control.json
```

The browser control verifies the repository's Chrome executable hash/version.
The npm and Rust hosts independently check the actual selected DOM profile.
Both modes currently expect every assertion to pass. A failure stays an
unexpected failure; no expected-failure override is added for a product gap.
The report keeps mode, engine, resource hashes, raw subtest names/status and
completion. Wrong counts, duplicate names and missing completion stop the run.

The adapters execute the original testharness and authored scripts. They parse
fixture markup before script execution. The two reviewed files need only
synchronous DOM operations and promise microtasks, with no navigation, workers,
parser-time execution or elapsed timers. The native/npm timer queue only drains
zero-delay tasks; it does not establish general event-loop conformance.
`testharnessreport.js` is pinned as a resource but its UI reporter is replaced
with result callbacks. Assertion functions and authored tests are unchanged.

A report validates the artifact actually supplied to the runner. Keep its build
source/SDK receipt alongside reports; a hash alone cannot prove source identity.
