# npm classic host audit

Source: `e6b18895b`. This is a bounded host guard audit, not a full battery,
installed-package freshness proof, parser timing proof, or browser host certification.

`routes.json` lists all frozen 401 npm routes and resource preflight for the 236
authored node/collection/traversal/classic routes in this audit scope: 149 generic
authored worker, 65 authored source wrapper, and 22 classic. All 236 preflight.
The other routes belong to separate host audits. Static preflight runs no WPT test.
The source commit, tracked diff hash, source module hashes and exact WPT resource
hashes are retained; they are not independent attestation of the runtime binary.

`classic-controls.log` compares each of 23 exact registered classic sources against the same
execution without the new guard. This includes the 22 selected classic routes and
`Range-mutations-replaceData.html`, which is outside the frozen common 401. Every original result array and completion record
matches exactly. Their baseline/checked result hashes are retained. The guard
checks nine assertion families used by these exact source/helper bytes. All nine
intentional failures must reach callbacks with exact names/status/messages; their
raw receipt is separate from original WPT rows. All nine swallowed-assert controls
reject. Four fault controls change real npm Node/NodeIterator/TreeWalker methods;
original WPT failures remain visible. Timer cleanup is checked on success/error.
No test source, helper, runtime assertion, error constructor or expected result is
weakened. Reporter output remains suppressed and the full document is preparsed;
results still require classic host confirmation, including the VM error-realm split.

The consumer log records 252 pass, zero fail, nine environment skips. Those skips
are not claimed as execution. The focused real controls record 11 pass, zero skip.
The normal source hook records 2232 tests, 2229 pass, zero fail, one skip and two
pre-existing TODOs; 100% lines/functions and 97.40% branches.

Replay from the source commit with real existing parser assets available:

```sh
WPT_ROOT=/path/to/pinned-wpt node --test harness/dom-wpt/npm-classic-worker.test.mjs harness/dom-wpt/npm-classic-assertion-proof.test.mjs
node harness/dom-wpt/npm-node-host-audit.mjs /path/to/pinned-wpt docs/evidence/dom-conformance-v0.8.11/npm-classic-host-audit/frozen-selection.json
```
