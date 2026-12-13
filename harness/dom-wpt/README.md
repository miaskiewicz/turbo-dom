# DOM WPT measurement

This measures **selected Web Platform Tests**, not overall DOM Standard
conformance. The initial cohort covers two TreeWalker files. The npm runtime
and browser-env are separate implementations; this runner currently measures
only the npm runtime. A browser-env adapter remains to be built.

The WPT revision is pinned in `run.mjs`. Get that exact revision in a clean WPT
checkout. It needs `dom/traversal`, `dom/common.js`, and `resources` available.
No network is used by the runner. Run from this checkout:

```sh
node harness/dom-wpt/run.mjs --wpt /path/to/wpt > npm-wpt.json
node harness/dom-wpt/run.mjs --wpt /path/to/wpt \
  --chrome /path/to/Google\ Chrome\ for\ Testing \
  --playwright /path/to/node_modules/playwright-core > chrome-wpt.json
```

Optional `dom/.../*.html` arguments replace the default cohort. The Chrome
executable must match the repository's pinned 158.0.8127.88 SHA-256. Chrome
uses a local loopback server and Playwright. It runs the original test files;
the server appends result callbacks to `testharness.js` so it can report
individual subtests. The npm adapter loads the real WPT harness and scripts in
order. Each file runs in a separate process with a timeout. Output includes the
WPT revision, implementation commit, selected file hashes, result names,
completion status, failures and harness errors. A test failure is data and does
not itself cause a nonzero exit; incomplete files and runner errors exit 2.

Limits: npm parses the complete HTML before executing scripts, eagerly exposes
runtime globals into a Node VM and synthesizes a window load event. It does not
model browser parser-time execution, navigation, workers, frames, or every WPT
resource type. Arbitrary DOM WPT files may fail to start or yield misleading
results due to these adapter limits. Investigate each result and compare the
same file and subtest with Chrome before attributing it to the runtime. Missing
or incomplete tests are harness errors, not passes. Test-file selection is
manual and neither unselected nor unsupported WPT files enter a denominator.
Use a pinned full-suite manifest and a broader adapter before claiming coverage
of the DOM Standard.

The existing `npm run conformance` is a separate html5lib tree-construction
check. Its percentage and source-code coverage floors are not DOM Standard
conformance scores. The DOM Standard links to WPT as its test suite:
https://dom.spec.whatwg.org/.
