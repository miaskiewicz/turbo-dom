# TreeWalker filter controls

`treewalker-filter-chrome.cjs` uses Chrome for Testing 158.0.8127.88 for
boolean, zero, fractional, negative, Infinity, NaN and BigInt filter results;
show masks; nested filter reentry; callback receivers; getter errors and retry;
and filter property descriptor. Source SHA-256:
`23d8abfd1578f06e42ba861a16423fced0666a8f34d6e3182c324ff380e610f9`.
Output SHA-256:
`5fad5f7461b7afcf31b6965b7593e8023ccf0bc5f12058d965da210ad2f3d137`.
The Chrome executable SHA-256 is
`61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`.

The npm `dom/traversal/TreeWalker.html` worker output in `npm-wpt-result.json`
(SHA-256 `8815886f3a0678347fef1f0fe3c3543727fca8f9d2582d40989955bce26d2e8a`)
has 60 failures out of 761 cases; the earlier d365 run had 72. This run used
base `771886a44` plus the uncommitted JS changes. Host outcomes remain
provisional. The remaining traversal/reentry issues and page-writable tree
and nodeType access are not addressed by this filter-only change.

Eight paired Node runs compared exact archived `771886a44` to this WIP with
the same injected native parser. Each round made 100,000 firstChild calls with
no filter. Median per-process medians were 1.565 ms base and 1.598 ms WIP;
per-run ratios were 1.008–1.126. Raw samples are in `paired-perf.json`
(SHA-256 `7d2ce59f18a42ee826ef0e97d3d7502e64d2da675be8b54e4c5217067dff8c95`).
The sample is noisy and does not establish a general performance bound.

The npm coverage command returned success with 1,776 passes, one skip and no
failures. It reported 100% lines/functions and 97.02% branches against the
configured 97.3% branch threshold. Native parser and combined addon used for
the gate were built at `a43ca62d3`; the tracked Rust build inputs match the
`771886a44` base.

At clean rebased commit `77687c1ca`, the same WPT output was reproduced with
unchanged SHA-256. The full npm gate returned success with 1,778 passes, one
skip and no failures; it reported 97.03% branches against the configured 97.3%
threshold. The addon build inputs still match `a43ca62d3`.
