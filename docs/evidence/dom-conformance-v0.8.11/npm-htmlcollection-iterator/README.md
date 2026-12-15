# HTMLCollection iterator controls

`htmlcollection-iterator-chrome.cjs` uses Chrome for Testing 158.0.8127.88.
It checks absent iterable methods, Symbol.iterator membership and identity,
generic borrowed calls, live mutation, named `forEach` and `values`,
removal during NamedNodeMap iteration, and
NodeList method presence. Source SHA-256:
`8cf755916836bcac82dd2bb030aabc91142f215b3020d764369847b65c6a0731`;
output SHA-256:
`f513bafcb4bf0e5618083d25db4101811caa1f570ad6166ec58e1217a69b8ab5`.
The Chrome executable SHA-256 is
`61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`.

The npm `dom/collections/HTMLCollection-iterator.html` output in
`npm-wpt-result.json` (SHA-256
`1b0da6b086f1611ce8fcccdfa6165c2cb9ae1c5924c266be730ff67803558e12`)
has six passing cases; the earlier d365 run had two failures. This run used
base `e1e6e8525` plus the uncommitted JS changes. Host outcomes remain
provisional. Existing page-writable tree, attribute and collection internals
remain outside this change.

Eight paired, alternating Node runs compared exact archived `e1e6e8525` to the
WIP with the same injected native parser. Each round made 200,000 indexed
collection reads. Median per-process medians were 13.657 ms for the base and
13.645 ms for WIP; per-run WIP/base ratios were 0.980–1.019. Raw samples are
in `paired-perf.json` (SHA-256
`7ec654f2aad2ab07e381d5be38f24a2ae1e147fa6eef30a3cdeaa731410b6599`).
This small sample does not establish a general performance bound.

The npm coverage command returned success with 1,772 passes, one skip and no
failures. It reported 100% line/function and 97.04% branch coverage against a
configured 97.3% branch threshold. Native parser and combined addon used for
this gate were built at `a43ca62d3`; the tracked Rust build inputs match the
`e1e6e8525` base. Existing tests that assumed snapshot attribute iteration or
HTMLCollection iterable helper methods were corrected to match the pinned
Chrome control; the remove-all test still snapshots explicitly.

At clean rebased commit `dccd157d5`, the same WPT output was reproduced with
unchanged SHA-256. The full npm gate returned success with 1,775 passes, one
skip and no failures; it reported 97.02% branches against the configured 97.3%
threshold. The addon build inputs still match `a43ca62d3`.
