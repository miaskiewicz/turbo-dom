# Web IDL checks

Separate from the behavioral DOM WPT harness. Loads the original WPT testharness,
WebIDL2 parser and idlharness; feeds full pinned IDL definitions into IdlArray.
The JSON plan lists tested specifications, dependency specifications and real
object expressions. Dependencies use WPT's add_dependency_idls API. No IDL
members, failed assertions or unsupported interfaces are filtered out.

The required WPT revision is e4262470e942d456c363f674c6b5eec749845aca. Every
loaded resource must exactly match its Git blob; SHA-256 digests are recorded.
This is a custom DOM object sample, not the upstream dom/idlharness.window.js
fixture and not full Web IDL certification.

```sh
npm run conformance:webidl -- --engine=npm --mode=strict --output=/tmp/npm-spec.json
npm run conformance:webidl -- --engine=npm --mode=chrome --output=/tmp/npm-chrome.json
node harness/webidl/run.mjs --engine=rust --mode=strict --probe=/path/to/wpt_classic_probe --output=/tmp/rust-spec.json
node harness/webidl/run.mjs --engine=rust --mode=chrome --probe=/path/to/wpt_classic_probe --output=/tmp/rust-chrome.json
node harness/webidl/run.mjs --engine=chrome --chrome=/path/to/Chrome158 --output=/tmp/chrome.json
node harness/webidl/compare.mjs /tmp/chrome.json /tmp/rust-spec.json /tmp/npm-spec.json
node harness/webidl/group.mjs /tmp/chrome.json /tmp/rust-spec.json /tmp/npm-spec.json
node --test harness/webidl/npm-window.test.mjs
```

Use --wpt=/path/to/pinned/wpt or --plan=/path/to/plan.json as needed. Strict maps
to the runtime's `spec` mode. Chrome mode pins profile 158. The Chrome binary must
report major version 158. Chrome uses original scripts served on local HTTP;
loopback access is required. Rust uses the existing wpt_classic_probe: build with
`cargo build -p turbo-dom-browser-env --example wpt_classic_probe` and the repo's
required pinned V8 SDK environment.

Npm runs in a fresh process using the runtime's withOwnedGlobalWindow. It checks
actual Window/global identity, defaultView, prototype, private Window brand and
native HTMLCollection. Native parser and collection bindings are required; npm's
DOM backend is still JavaScript. No constructor is invented by the harness.
WPT makes nonconfigurable global declarations, so this dedicated process is
disposed after the runtime revokes Window authority. This is recorded explicitly.

Reports retain every raw result, including one expected failing control and one
passing control. Controls are excluded only from the measured summary. A result
is comparable only when controls pass, completion status is zero, inventories
match by unique names, and pinned resources match. Exit code 0 means no measured
failures; 1 means measured failures; 2 means invalid/incomplete harness output.

`results/` preserves initial measurements. `results/before/` keeps measurements
before the owned Window descriptor fix using the corrected object plan.
`results/final/` uses `dom.json` and the descriptor fix. The early plan used an
HTML document and HTML div as primary Document/Element instances; the final plan
uses `new Document()` and an XML Element, so those primary-interface failures are
not mistaken for engine defects. Initial raw rows remain unchanged.

The recorded Node version is 26.11.0. Chrome is 158.0.8127.88. Rust probe came from
unchanged bf213 source in /private/tmp/turbo-dom-next50-feature, built with the
pinned V8 SDK into /private/tmp/turbo-dom-next50-native-target. These measurements
do not establish parity:

| Engine | Mode | Pass | Fail | Total |
| --- | --- | ---: | ---: | ---: |
| Chrome 158 | reference | 1488 | 16 | 1504 |
| Rust browser-env | spec | 1470 | 34 | 1504 |
| Rust browser-env | Chrome 158 | 1470 | 34 | 1504 |
| npm | spec | 1130 | 374 | 1504 |
| npm | Chrome 158 | 1132 | 372 | 1504 |

All five final runs complete with status zero and verified controls. Rust differs
from Chrome on 18 rows; npm differs on 358 spec / 356 Chrome-profile rows.
`failure-groups.json` retains cause buckets plus every raw failure and Chrome
status. Buckets are triage labels, not proof that each row has one root cause.

A later Rust binding fix is recorded separately in `results/rust-fixed/`.
Both Rust modes now pass1488/fail16 of1504; every named status matches the recorded
Chrome158 reference. The18 differing rows were14 required argument checks,
AbortSignal.timeout/any enumerability, Event.prototype writability and
CDATASection's constructor inheritance after Text is replaced. This establishes
status agreement for this sample only; the16 shared failures and untested object
interfaces prevent a claim of full Web IDL conformance. Original reports above
remain unchanged. The hardened driver also verifies native process exit and the
Rust mode's PI attestation, with negative transport tests in `transport.test.mjs`.
