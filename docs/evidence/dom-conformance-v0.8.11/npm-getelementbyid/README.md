# Document getElementById controls

`getelementbyid-chrome.cjs` uses Chrome for Testing 158.0.8127.88 to check
missing, empty, null, undefined and Symbol arguments, receiver branding, and
conversion that mutates the searched document. Source SHA-256:
`161d29452613c2a837d00b84f0b073c14aa3a76b642577b6d70ee821358c660f`;
output SHA-256:
`1edabeae03da5652994fdb441000cc58f6d132137a30f5b4c622c374b847b5ff`.
The Chrome executable SHA-256 is
`61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`.

The npm `dom/nodes/Document-getElementById.html` worker output in
`npm-wpt-result.json` (SHA-256
`40c2dddbaddcb8da088aa56f179496ae9dbbdf49ff7977a5810bebfdf9a71b2e`)
contains 18 passing cases. The earlier d365 run had three failures. The new
run used `b2cb81e0b` plus this uncommitted JS change. Host results remain
provisional. Existing page-writable tree, attribute and cache internals are
outside the scope of this argument-handling change.

For eight paired, alternating Node runs, the exact archived `b2cb81e0b`
runtime and this WIP used the same injected native parser. Each round made
200,000 warm cached ID reads. Median per-process medians were 0.947 ms for the
base and 0.925 ms for WIP; per-run WIP/base ratios were 0.918–1.052. The raw
samples are in `paired-perf.json` (SHA-256
`aa696f20c137396e5e08ee58c2b6656e599578cb429ebefcfcc84260a2c3ec02`). This
small noisy sample does not establish a general performance bound.

The npm coverage command returned success with 1,763 passes, one skip and no
failures. Its output reported 97.02% branch coverage against the configured
97.3% threshold. The native parser and combined addon used for this gate were
built at `a43ca62d3`; the tracked Rust build inputs match the `b2cb81e0b` base.

After rebase, the same WPT output was reproduced at clean commit `ae0941571`;
its result SHA-256 is unchanged. The full npm gate at that commit returned
success with 1,763 passes, one skip and no failures, while displaying 97.02%
branch coverage against the configured 97.3% threshold. The addon build
inputs still match those of `a43ca62d3`.
