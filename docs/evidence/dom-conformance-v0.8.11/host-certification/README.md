# DOM WPT host certification matrix

The frozen common set is the 401 exact source/URL pairs in
[`frozen-common-5afb.json`](frozen-common-5afb.json). It records each route,
provisional marker and preflight resource hash. The full preflight is
[`frozen-preflight-5afb.json`](frozen-preflight-5afb.json). The WPT checkout is
`e4262470e942d456c363f674c6b5eec749845aca`; the clean implementation was
`5afb377743961ef9110ba8cf9c2f8bf441b15f9e`. The selected-list SHA-256 is
`2a3bf3127e6f7b9f613343575af7e1a3c84dcf49a84ec6f905dbd7c4712722c3`.

All 401 entries passed resource preflight on all three hosts. This is a route
and input count, not a count of tests that ran or passed. The number executable
end to end on fresh source-identified final builds is **not yet established**.
The 280 entries without a known adaptation are not certified. The other 121
are provisional. A later audit found that 10 of the 280 use a synthetic load
on both local hosts; their historical classification is unsafe and is being
changed to require evidence and provisional reporting. The frozen source/URL
set itself does not change. The full preflight file is a historical plan: the runner
rejects it when implementation identity changes. After adapter changes, make a
fresh preflight and compare its selected-list digest with the frozen digest.
If a host must be held, report that blocker; do not silently shrink the set.

## Shared route groups

Each row is one exact npm/native/Chrome route combination. Counts include
variants, not WPT subtests. The provisional column counts variants with at
least one known host adaptation. All rows still need final-build and execution
proof. The JSON inventory gives the exact members.

| npm worker | browser-env worker | Chrome worker | Variants | Provisional |
| --- | --- | --- | ---: | ---: |
| worker | nodes-document | chrome-worker | 140 | 1 |
| nodes-npm-authored | nodes-document | chrome-worker | 63 | 11 |
| nodes-generated | browser-env-generated | generated-chrome | 30 | 8 |
| worker | browser-env-document | chrome-worker | 30 | 1 |
| npm-xml | xml-browser-env | xml-chrome | 25 | 25 |
| npm-window-event | events-document | chrome-worker | 23 | 23 |
| npm-classic | ranges-classic | chrome-worker | 22 | 22 |
| worker | events-document | chrome-worker | 18 | 5 |
| worker | ranges-load | chrome-worker | 10 | 0 |
| worker | browser-env-worker | chrome-worker | 10 | 0 |
| observable-async-npm | browser-env-async | generated-chrome | 7 | 7 |
| nodes-generated | browser-env-async | generated-chrome | 5 | 5 |
| npm-window-event | events-synchronous-async | chrome-worker | 4 | 4 |
| worker | events-synchronous-async | chrome-worker | 3 | 0 |
| npm-window-event | frame-realm-document | chrome-worker | 2 | 2 |
| worker | range-shadow-native | chrome-worker | 2 | 2 |
| nodes-npm-authored | browser-env-document | chrome-worker | 2 | 0 |
| nodes-generated | abort-any-window | abort-any-window | 1 | 1 |
| events-passive-npm | browser-env-async | generated-chrome | 1 | 1 |
| npm-window-event | observer-authored-async | chrome-worker | 1 | 1 |
| take-records-npm | observer-authored-async | chrome-worker | 1 | 1 |
| worker | ranges-classic | chrome-worker | 1 | 1 |

## Capability proof and remaining work

| Host family | Existing evidence | Still needed before certification |
| --- | --- | --- |
| Authored HTML: `worker`, `nodes-npm-authored`, `nodes-document`, `browser-env-document` | Exact inputs are snapshotted. Several adapted fixtures require source-specific guards and provisional evidence. | Audit parser and script order per fixture, conditional branches and callback errors. Run exact IDs against Chrome on final builds. The npm generic worker can lose earlier subtest results after a top-level throw; fix and test that error path. |
| Generated Window: `nodes-generated`, `browser-env-generated` | Frozen source and harness inputs; named fixture guards cover specific realm and callback gaps. | Verify actual global identity, title, source order and all feature-dependent branches for each admitted source. Run broken-provider and assertion-delivery controls where the fixture could pass without exercising the feature. |
| XML: `npm-xml`, `xml-browser-env`, `xml-chrome` | The npm host uses pinned Saxes and records the preparsed split-Window model; exact tree comparisons exist for its admitted fixtures. | The host is not the npm XML parser. Preserve provisional outcomes and prove each fixture's DOM and script needs on final builds. Internal-subset comment/PI cases remain unsupported: the observed Chrome document tree differs from Saxes. |
| Events: `npm-window-event`, `events-document`, `events-synchronous-async`, `events-passive-npm` | Exact-source guards check selected listener delivery, assertion forwarding, passive behavior and old-evidence rejection. | Extend proof to each fixture's actual target, type, phase and error path. Synthetic probes do not establish browser task, realm or layout behavior. Fail closed when the guard cannot show the assertion reached WPT. |
| Classic and Range: `npm-classic`, `ranges-classic`, `ranges-load`, `range-shadow-native` | Classic sources/helpers are pinned; classic host evidence keeps adapted results provisional. Native deleteData completed 564 matching Chrome IDs. | Prove parsed document, script order and load behavior for each selected source. Load-driven hosts need actual load/ID controls; synthetic location and load stay provisional. Slow or timed-out tests must not count as complete. |
| Async and observers: `observable-async-npm`, `browser-env-async`, `observer-authored-async`, `take-records-npm`, `abort-any-window` | Source-specific broken-observer, inter-script checkpoint and abort-delivery controls exist. Native virtual clock and npm task/VM models are marked provisional. | Validate actual microtask drain, task ordering, completion and failure propagation for each source on fresh builds. A timer or synthetic checkpoint does not certify browser event-loop semantics. |
| Named globals and frames: `frame-realm-document` | Exact fixtures stage named IDs or blank frames with required evidence; moveBefore style controls include a no-op-move negative test. | Staged globals/frames do not prove navigation, unload or real child-realm creation. The selector-matching fixture explicitly marks layout flush `not-probed`. Keep results provisional. |
| Chrome: `chrome-worker`, `generated-chrome`, `xml-chrome`, `abort-any-window` | The executable is pinned to Chrome 158 and workers use reviewed source/resource snapshots. | Recapture with the final common list and validate exact source hashes, generated wrapper, MIME, subtest names and outcomes. Chrome failures remain uncomparable controls. |

First priority is to repair error/result retention and audit the two largest
authored groups. Next, run source-specific negative controls for callback and
conditional branches, then validate async/XML/frame adaptations. Finally,
build npm and browser-env from the same clean final source, record commands and
binary hashes, regenerate preflight with the frozen digest, and run exactly the
same 401 pairs in all three hosts. This matrix records gaps; it does not grant
certification to an adapter or product.

For the final run, supply the refreshed full preflight with `--common-selection`
and this directory's `frozen-common-5afb.json` with `--frozen-selection`. The
runner rejects changed or missing pairs before executing a battery. The guard
does not certify resource contents or host semantics; those still require the
fresh preflight and controls above.

## Audit updates after the freeze

At `3b1272d7`, `observable-event-target.window.js` is held on npm and
browser-env. A broken subscriber that never calls its callback made its passive
subtest pass on both local hosts. The hold rejects old pass and failure reports.
The frozen 401-pair digest stays unchanged; a full run must wait for an
exact-source delivery and assertion guard or another faithful host fix.

A separate negative control found that `NodeList-Iterable.html` can report all
eight subtests passing when a five-entry NodeList iterator yields no values.
The local-host hold and an iteration proof are in progress. Do not treat this
historical preflight entry as certified.

At `26c71649`, the Observable passive Window fixture has a source-scoped
subscriber count and WPT assertion wrapper. Its local outcomes require new
proof and stay provisional; no missing Observable API is supplied by the host.
The NodeList iteration case is held on both local hosts: a five-entry list with
an empty iterator falsely passed its for-of subtest. The Observable map Window
variant is also held: a broken source that skipped teardown and swallowed its
subscriber assertion still produced a passing mapper-error subtest. Old local
reports for both held cases are rejected. Chrome remains reviewed. Both exact
pairs stay in the frozen 401; restore each only after its real-harness negative
controls and source-scoped proof pass.

At `b7405ce9`, the NodeList and Observable map pairs are restored with exact
source-scoped guards. NodeList checks the original loop's iteration count and
uses a captured WPT assertion sentinel. Observable map wraps its subscriber
assertions in a WPT step and checks that the assertion-bearing path ran. Both
local outcomes require new evidence and remain provisional. A fast plan again
has all 401 frozen pairs with the same digest: 134 provisional and 267 with no
known adaptation. This is not a fresh resource preflight or execution result.
