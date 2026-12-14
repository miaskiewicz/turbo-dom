# Frozen DOM WPT Chrome control

`chrome.json.gz` is the complete, unchanged Chrome battery report, compressed
with `gzip -n -9`. It ran the 401 frozen DOM source/URL pairs on implementation
commit `7c1e278a98990b9d1525025483b57477ecb3cbc0` and WPT revision
`e4262470e942d456c363f674c6b5eec749845aca`. The frozen selection SHA-256 is
`2a3bf3127e6f7b9f613343575af7e1a3c84dcf49a84ec6f905dbd7c4712722c3`.

The pinned Chrome 158 executable SHA-256 was
`61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`.
All 401 variants completed: 46,729 subtests passed and 319 failed. Chrome
failures remain control results and are not evidence of local-host failures.

The compressed report SHA-256 is
`9f087eda5b3da7855f5280cf6b7d3dddba61209dcda575f71897c122698bdb7a`;
the uncompressed report SHA-256 is
`72616a3fcb1c7c614028503d1ed21e39361ff869ef90908e3e7ee50de4bdac57`.
This report identifies the measured build; it does not certify later commits.

## First three-host run

All three reports use the same frozen selection and the fresh resource
preflight in `preflight.json.gz`. The preflight found all 401 pairs ready;
135 had a known provisional host and 266 had no known adaptation. Preflight
does not prove an adapter is faithful or a test will complete. Build commands,
artifact hashes and generator recovery details are in `build-provenance.json`.

| Host | Completed variants | Harness errors | Timeouts | Ordinary pass / fail | Provisional pass / fail |
| --- | ---: | ---: | ---: | ---: | ---: |
| Chrome 158 | 401 | 0 | 0 | 46,729 / 319 | — |
| npm | 400 | 1 | 0 | 1,561 / 1,470 | 38,062 / 5,874 |
| browser-env | 397 | 2 | 2 | 2,201 / 114 | 43,723 / 118 |

These are observed subtest statuses, not confirmed cross-host parity. Local
provisional counts combine virtual-clock, split-Window, synthetic-load and
classic-host categories; the full reports preserve each category and result.
Chrome itself failed some subtests, so those controls cannot establish a local
failure. Actual comparison also excludes incomplete and mismatched variants.
The browser-env comparison classified 382 variants as comparable, four as
excluded and 15 as uncomparable. It reported 80 ordinary local subtest failures
against passing Chrome controls; adapted results remain in their provisional
categories.

The npm harness error was the WPT reporter in `Node-textContent.html`. The
browser-env harness errors were `abort-signal-any.any.js` and
`Event-dispatch-order.html`; the former exposed abort propagation ordering,
and the latter a stale host probe-shape check. The two browser-env timeouts
were `processing-instruction-attributes.html` and
`processing-instruction-attributes-clone-and-range.html`. Later fixes and
targeted reruns must be recorded separately; they do not alter this first run.

Compressed report SHA-256 values:

- `npm.json.gz`: `0ab23155666a64881b8d2e2ce44bd01bf0c3688aa393e7a7d2583dcbc6a6e044`
- `browser-env.json.gz`: `8d702fcfe4706ec621bed89fe993993373a425df8dad8c3e803fc0e0d1da7f09`
- `preflight.json.gz`: `8df86addb732411ef410d979b1e10b8867e1556ebd0c6fa9692c95470997dc15`
