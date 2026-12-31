# WPT expansion batch 4 candidate suite

This work list fixes 8 distinct source/URL pairs beyond `dom-401` and
`dom-next50` at pinned WPT revision
`e4262470e942d456c363f674c6b5eec749845aca`, selected by the v0.8.12 WPT
expansion plan at `.evidence/release-0.8.12/handoff-wpt-expansion-plan/PLAN.json`
batch index 3. It is a candidate selection, not a passing release suite. No
expected passes live here. Like every other suite under this directory, the
variants retain their failures visibly.

`wpt-batch-04.selection.json` fixes the 8 source/URL pairs.
`wpt-batch-04.resources.json` holds the transitive resource closure — 8
originals plus 2 shared harness files (`resources/testharness.js`,
`resources/testharnessreport.js`) and 2 range-mutation fixtures
(`dom/common.js`, `dom/ranges/Range-mutations.js`) — measured by direct
inspection of the originals' static `<script src>` references.
`wpt-batch-04.suite.json` binds every file's bytes to its sha256.

The selection covers:

- `moveBefore()` interactions with `<object>` (crash regression,
  `object-crash-regression.html`) and with HTML/SVG `<script>` elements
  (`script-move-before.html`).
- `Range.prototype.expand()` crossing declarative shadow roots
  (`Range-expand-shadow.tentative.html`, Blink non-standard API, tentative).
- Range mutation under direct `data` IDL attribute writes
  (`Range-mutations-dataChange.html`, `meta timeout=long`).
- XPath evaluation over detached attributes and disconnected subtrees
  (`xpath-evaluation-detached-nodes.html`).
- `Event.stopPropagation()` across `Element`, `EventTarget`, `Window`,
  `MessagePort`, and `Document` targets
  (`Event-stopPropagation-cancel-bubbling.html`).
- `EventListener.handleEvent()` resolution and `this`-binding
  (`EventListener-handleEvent.html`).
- `MouseEvent` construction with `clientX` adjustment to `offsetX` after
  retargeting through the 8px body margin (`mouse-event-retarget.html`).

Diagnostic four-lane execution (native parser × spec DOM conformance,
native × chrome-158, wasm × spec, wasm × chrome-158) under the npm JS runtime
ran against these variants in this worktree; the raw lane JSONs and the
aggregate `BATCH-04-RESULT.json` live under
`.evidence/release-0.8.12/wpt-expansion/batch-04/`, gitignored per the
repository's `.evidence/` convention. The Rust browser-env lanes are not
wired here (no V8 archive + rtdom document host hooked in this worktree).
Chrome 158 oracle controls are deferred: `scripts/agent/record-chrome-control.sh`
refuses probes without a hash-pinned source in
`scripts/agent/chrome-oracle-probes.json`, so landing those captures needs the
eight new probes and their pinned hashes reviewed in a separate change.

Promotion to a release suite requires the `dom-next50` promotion contract:
reviewed resource closure (already here), fresh four-lane execution of the
final list, and separate Rust browser-env execution; Chrome-profile expected
deviations are not converted into raw passes. Each case must retain raw
stdout/stderr and source/binary identity.
