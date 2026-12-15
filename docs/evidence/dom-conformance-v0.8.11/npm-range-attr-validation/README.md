# Range Attr validation controls

`range-attr-chrome.cjs` uses Chrome for Testing 158.0.8127.88 for invalid Attr
start containers and insertion nodes, partially selected ranges, missing and
non-Node arguments, and mutation/error order. Source SHA-256:
`4fb299f5793a11ad3c3063b539894f6bd7cb864d236788d1b3494da487d06d8f`;
output SHA-256:
`f5b821615c3f40413c6c7e4a864dca178b3c1e7966158f590d3aaa3f6ae31459`.
The Chrome executable SHA-256 is
`61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`.

The npm `dom/ranges/Range-attribute-nodes.html` worker output in
`npm-wpt-result.json` (SHA-256
`1ab56bbf859f16657c6f33df259b7ee7af3982e20d83f4ec17e5e9a6ff3aa0fc`)
has 26 passing cases; before this change it had three failures. The run used
base `bbbf7c88e` plus this uncommitted JS change. Host outcomes remain
provisional. Existing page-writable tree, parent and range traversal internals
remain outside this change.

Eight paired Node runs compared exact archived `bbbf7c88e` to this WIP with
the same injected native parser. Each round made 10,000 normal Range insertion,
removal and reset loops. Median per-process medians were 4.098 ms base and
4.116 ms WIP; per-run WIP/base ratios were 0.979–1.015. Raw samples are in
`paired-perf.json` (SHA-256
`2f8211dc7424cfcde37c5166d9c1214c32d64182d42eb2ce0f8d33358e89bd99`).
The small sample does not establish a general performance bound.

The npm coverage command returned success with 1,789 passes, one skip and no
failures. It reported 100% lines/functions and 97.01% branches against the
configured 97.3% threshold. Native parser and combined addon used for the gate
were built at `a43ca62d3`; the tracked Rust build inputs match the `bbbf7c88e`
base.

At clean rebased commit `a80420139`, the same WPT output was reproduced with
unchanged SHA-256. The full npm gate returned success with 1,792 passes, one
skip and no failures; it reported 97.02% branches against the configured 97.3%
threshold. The addon build inputs still match `a43ca62d3`.
