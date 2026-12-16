# npm Web IDL runtime repair

Runtime commit: `810450cbe`. Original reports in `harness/webidl/results/final/`
remain unchanged. Fresh reports and all 1504 raw measured rows are in
`harness/webidl/results/npm-fixed/`. These use original pinned WPT resources at
`e4262470e942d456c363f674c6b5eec749845aca`, Node 26.11.0 and exact Chrome
158.0.8127.88. Both controls verify and all three harness runs complete with
status zero; npm transport also verifies the worker's successful exit.

| Engine | Mode | Pass | Fail | Total |
| --- | --- | ---: | ---: | ---: |
| Chrome 158 | reference | 1488 | 16 | 1504 |
| npm | spec | 1489 | 15 | 1504 |
| npm | Chrome 158 | 1488 | 16 | 1504 |

These counts are not full Web IDL conformance or exact Chrome status parity.
Fourteen failures are absent XSLTProcessor, shared with Chrome. npm has one
unexpected AbortSignal.prototype parent: its native-signal bridge still retains
native ancestry. Chrome mode also retains the pinned ProcessingInstruction
constructor length failure; spec mode implements its real constructor. Chrome's
Document unscopables failure comes from its extra fullscreen API entry, outside
this DOM sample. npm supports the DOM entries and passes that assertion. No
fullscreen or XSLT interface is fabricated to match a failing reference row.
Thus spec differs on three named statuses and Chrome mode differs on two.
The comparison and failure-group files retain the exact names and assertions.

Changes use real private Event/Element/DocumentType/ShadowRoot state, enumerated
prototype descriptors, branded calls, required arguments and Window-owned node
constructors. Required browser methods retain their receiver checks before
conversion. Range and node factories use their genuine Window prototypes;
mutation records and current-event globals have their correct descriptor shape.
The PI compatibility decision has a fresh pinned direct Chrome control, including
collector and executable hashes, in `webidl-shape-chrome-158.json`.

Private parser, selector and CSS consumers were migrated from former own data
properties to the new private identity/accessor storage. Native CSS retains its
original-helper checks and rejects altered descriptors. Existing corruption
checks now use explicit property definitions to shadow readonly platform fields.
The final focused event/shape run passes 40/40; the shape, inert, component and
registry run passes 9/9. The owned-global and transport harness checks pass
7/7 with WPT_TEST_ROOT set, including the native-producer negative CLI control.
CSS host ABI/version validation passes.

Full Node tests were run on an isolated parent checkout and the fixed checkout,
with the same physically copied native/WASM hosts and generated packages:

| Checkout | Tests | Pass | Fail | Skip | Todo |
| --- | ---: | ---: | ---: | ---: | ---: |
| parent baseline | 2591 | 2549 | 33 | 7 | 2 |
| fixed | 2593 | 2559 | 25 | 7 | 2 |

There are zero newly failing test names and eight resolved names. Existing
failures are retained; they are not counted as passes or skipped by this work.
The manifest lists both sets and the exact binary hashes. Earlier symlink-host
runs are retained separately; their missing generated files and path-identity
failures were resolved before the physical-host comparison. Two final Event
edits (receiver-check order and private cancellation state) were covered by the
40-case focused run after the full comparison; their source hash is recorded.

Run `node docs/evidence/dom-conformance-v0.8.11/npm-webidl/verify.mjs` to verify
compressed logs, status inventories, controls, counts and the absence of new
named failures. Source hashes describe the recorded commit; future edits do not
rewrite this evidence.
