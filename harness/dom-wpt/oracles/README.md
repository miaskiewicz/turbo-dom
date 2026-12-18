# Native Tree Chrome controls

These controls pair the Rust `dom_native_conformance` example with a pinned Chrome
158 observation for every case ID. They are a targeted semantic comparison. They
are not WPT runs and do not establish complete DOM conformance.

## Record at the final run

Recording Chrome results is separate from running the turbo-dom battery. Use the
explicit pinned Chrome executable and a fresh output path:

```sh
node harness/dom-wpt/oracles/collect-native-core-chrome.mjs \
  --chrome "$CHROME_EXECUTABLE" \
  --out harness/dom-wpt/oracles/native-core-chrome158.json
```

The collector checks the repository's exact browser version and executable hash.
It hashes its own source, the browser probe and the native example; it records
launch options and one full observation for each matching native case ID. It
fails on missing, duplicate or extra IDs. Output is written with exclusive-create
semantics. A one-case wiring check is available with `--self-test`; it emits
unavailable IDs and is intentionally not an admissible full oracle.

Once the native example has been built and run at the final phase, save its JSON
output, including output from a nonzero exit, then compare:

```sh
node harness/dom-wpt/oracles/compare-native-core-chrome.mjs \
  --native /path/to/native-observations.json \
  --oracle harness/dom-wpt/oracles/native-core-chrome158.json
```

The adapter rejects stale source/browser pins and incomplete or duplicate cases.
It compares complete observed values, independently of native pass/fail labels.
A panic, missing native value, failed Chrome observation or disagreement is
reported explicitly and gives a nonzero result. It also reports when a declared
native expectation differs from Chrome. A failed native case must not be hidden
by replacing its result with the expected value.

## Intentional boundary differences

The native Tree API exposes in-document tree operations, not a JS realm. Chrome
runs corresponding operations on detached HTML documents, each created by
`DOMParser`; every native case starts with a new parsed Tree. The control checks
DOM-observable results shared by both APIs, but these are not identical runtimes.

- **Cycle rejection:** Chrome throws `HierarchyRequestError`; the native primitive
  refuses the insertion without throwing. The common observation checks that
  ancestry stays unchanged. This deliberately does not claim matching exceptions.
- **Attr errors:** Native `Result` error strings are compared with Chrome exception
  names. This does not claim matching JS exception object shape, message, or timing.
- **UTF-16:** Strings are projected to numeric UTF-16 code units, including lone
  surrogates, so JSON transport cannot replace or normalize them. This comparison
  covers data and split results, not every Web IDL conversion or offset exception.
- **Mutation records:** Native synchronous records are paired with Chrome
  `MutationObserver.takeRecords()` before microtask delivery. The common checks
  cover targets, added/removed nodes and sibling identity; delivery timing, callback
  ordering, observer filters and browser event-loop semantics are out of scope.
- **Cross-document adoption and ownership:** Tree does not expose a JS
  `ownerDocument` or cross-document adopt operation. These cases are absent, not
  marked as passing. The selected cases check only identity within one document.
- **Insertion and escaping matrices:** Each engine runs the same finite inputs and
  independently reports disagreements with a small explicit model. A zero failure
  count is evidence only for those inputs; it is not an exhaustive parser or DOM test.
- **Serialization:** The result compares Chrome HTML serialization strings with
  Tree serialization for the fixture. The Tree serializer and Chrome can differ in
  supported node kinds or implementation-specific escaping; any difference is
  reported, never normalized away.

The native example's `unsupported` field remains part of comparison output. The
separate WPT runners are needed to exercise actual web-platform tests.
