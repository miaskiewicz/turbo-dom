# Focus-removal mutation continuation (#587)

This follow-up fixes the public mutation continuations exposed after the binding
began dispatching the already-reviewed pre-detach focus lifecycle. It does not
claim complete DOM or MutationObserver parity, a performance result, or consumer
application acceptance.

## Causal evidence

The independent diagnostic receipts are preserved byte-for-byte under
`crates/turbo-dom-browser-env/tests/oracles/focus-mutation-continuation-{33,36}`.
Their union contains 45 public operation/action combinations. The original native
runs failed 18 combinations: the 33-case receipt had nine failing cases/18
observable leaf differences; the 36-case receipt had nine failing cases/51 leaf
differences. These include exact native DOMException messages, post-blur cycles,
replacement removal order, multi-input source removal and destination adoption.

The new 86-case observer receipt retains that operation matrix and adds successful
and same-parent inverses, removal-time state, compound records, old-node adoption,
post-removal destination writes/reinsertion, and six representative observer
interest and adjacency/flush controls. The separate two-case review receipt
checks first registration during blur and an attributes-only subtree observer's
transient registration. No failed oracle case was removed or reclassified.

Every collector rechecked official current desktop Stable metadata and the
reviewed executable hash before recording: Chrome 158.0.8127.88, V8 15.8.62.31,
mac-arm64 executable SHA-256
`61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`.
The tests verify complete expected objects, source/receipt hashes, runtime identity
and exact case counts in normal and snapshot startup.

A review hypothesis that an empty initial child-list recipient cohort should not
install a destination scope was **disproved by actual Stable Chrome**. When the
first observer is registered and a child appended during replacement blur, Chrome
returns no records for the in-flight destination operation. The empty cohort is
therefore retained; the observed expectation was not changed to fit the source
hypothesis. Attributes-only subtree observers independently retain removal-time
transients even though they are not child-list record recipients.

## Implementation boundaries

* Initial structural admission and WebIDL conversion priority remain before their
  existing mutation stages. Multi-input conversion now validates the retained
  source-parent identity after blur instead of silently continuing after removal,
  reparenting or adoption. Destination receivers are retained as native wrappers
  and reentered in their current owner after conversion.
* Replacements remove their admitted old children at the operation-specific
  stage. Later author additions/reinsertions are not accidentally removed by a
  second replace-all pass. A late failure preserves the actual earlier removals.
* The destination-only observer scope is keyed by wrapper identity, with nested
  scope depth and explicit addition/removal adjacency checks. Nonadjacent writes
  flush the prior record; unrelated targets are delivered independently. This
  follows the grouping rules reviewed in Chromium tag `158.0.8127.88`,
  `third_party/blink/renderer/core/dom/child_list_mutation_scope.cc`; records are
  not unconditionally concatenated.
* Observer interest is captured at entry. Removal transients use the current
  registrations at each physical removal, including attributes-only observers.
  `disconnect`, `takeRecords`, late registration and representative flush orders
  have independent Chrome controls.
* Native effects and custom-element reaction payloads retain their actual stages.
  Accumulated observer payloads are independent copies. Trusted mutation consumers
  retain the original distinction: independent blur-authored mutations are
  immediate; the operation's own final compound is delivered once, with its
  retained removed objects and current-owner validated script candidates. A late
  failure reports actual removal without inventing addition. A host callback's
  sentinel does not replace the original DOMException.
* Nodes and sibling metadata crossing callbacks retain actual wrappers. The
  owner-aware suppression helper flushes first, then reenters the current native
  destination owner. Each removal revalidates owner, identity and parent after
  that flush. Physical removal precedes the ordinary mutation payload's wrapper
  projection; retained sibling identities come from that existing payload rather
  than extra eager wrapper calls. No Tree/RefCell borrow spans a JS callback. No cross-call geometry or
  style cache, raw-handle lifetime relaxation, or mutation retry was introduced.
* A real V8 cancellation from the blur listener exposed caught termination after
  the isolate's active flag had cleared. The lifecycle boundary now retains a
  local TryCatch and stops physical continuation on caught/terminated/active
  failure. The cancellation/recovery control runs normal and snapshot startup;
  it proves the input is not detached and the destination scope does not capture
  a later recovery mutation.

## Local receipts and validation scope

Original negatives and maps:
`/private/tmp/focus-selector-coverage-final/DIAGNOSTIC-{33,36}-{RED.log,MAP.json}`.
Additional raw controls and iteration failures are retained under
`/private/tmp/focus-mutation-continuation/`, including the original termination
continuation RED and the observer-record boundary RED. They are diagnostics, not
accepted release or performance gates.

The final focused/strict receipt is
`/private/tmp/focus-mutation-continuation/FINAL-GATES.json` and the per-step logs
next to it. Full coverage and broad combined-source gates belong to the parent
integration. Existing 88 primary, 24 boundary and 14 shadow focus controls remain
unchanged. No push, release pin change, tag or publication is part of this patch.

Final isolated focused gates: 24 focus, 10 mutation, 46 selector and 5 observer
test executions passed (the filters overlap). Targeted all-target strict Clippy,
formatting and the unchanged configured Rust complexity scan passed. The
configured scan has 539 files and continues to exclude browser-env; no ceiling,
coverage floor, exclusion or timeout was changed by this patch. Broader combined
coverage/runtime acceptance remains explicitly separate.
