# Focused old children in remove-all operations

This fix separates remove-all's observer snapshot from physical removal. It is
based on immutable failing controls `26a5fa60cf86b64e8a778099bd0ec4a16fb382c2`
(parent `89a07398`). The existing 33/36/86-case continuation controls are retained.

## Matching Blink source

The reviewed source is Chromium tag `158.0.8127.88`:

* [container_node.cc](https://raw.githubusercontent.com/chromium/chromium/158.0.8127.88/third_party/blink/renderer/core/dom/container_node.cc), SHA-256
  `f5284bf178c3c4e4f15b0b2449f7a8eedc121bfe1caadf5497fdd54d0569ad0c`.
  Local evidence copy: `/private/tmp/focus-old-container-node-158.cc`.
* `child_list_mutation_scope.cc`, cached at
  `/private/tmp/focus-mutation-continuation/child_list_mutation_scope.cc`, SHA-256
  `706fb0d4ad85f98ca1012b360f58cce101a496f5044e4e687a1b9f7b75bbbe44`.

`WillRemoveChildren` (lines 904–925) snapshots the original children and calls
`WillRemoveChild` plus detachment-observer notification before focus removal.
`RemoveChildren` (1115–1180) then removes focus, followed by physical removal of
only the children still in the destination. It does not detach a snapshot child
that blur moved elsewhere. `ReplaceChildren` (1912–1944) holds the destination
child-list scope across remove-all and append. `ReplaceChild` (684–868) has a
different removal sequence, retained by this change.

## Binding implementation

The observer-only `will_remove_child` builds the semantic payload and routes the
existing child-list accumulator/transients. It does not run custom-element,
media, slot, script-candidate or host-consumer mutation effects. Physical removal
runs those existing native effects without notifying observers a second time.
The destination accumulator remains active through incoming-node processing and
insertion, and existing exception/termination finishing remains in place.

The physical remove-all loop resolves each current first child and revalidates
both retained wrappers after projection and the existing quiet flush. An old
child moved or adopted by blur remains at its new location. Replace-one keeps
its existing relocation policy. Host consumers retain actual physical compound
notifications and immediate independent nested writes; the host self-removal
control still expects one consumer delivery, while its observer expectation is
two records, as independently observed in Chrome.

The seven-case and five-case receipts were independently recorded against
Stable Chrome `158.0.8127.88`, V8 `15.8.62.31`; source hashes, executable hash and
channel metadata remain in the committed controls. No oracle expectation,
timeout, floor or exclusion changed. The five-case comparison additionally runs
from snapshot startup. A separate two-case fresh Chrome control confirms that
remove-all clears focus once for the destination subtree, excluding the parent
itself: refocusing a later old sibling in blur does not cause another blur, and
a focused destination keeps focus. These comparisons run in both startup modes.
The first exploratory event probe accidentally retained its live event array
through recovery focus; its observation/run is retained as invalid evidence.
The accepted probe snapshots events before the recovery action, and both
normal/snapshot comparisons independently went RED on the extra second blur.
The minimal correction calls the existing guarded disconnection path once on
the destination with `include_root=false`; replace-one still passes `true`.

## Validation scope

The immutable RED handoff recorded 11 passing and three failing focused tests.
The first implementation run passed all 14 focused tests, including the original
controls and host/termination guards. The next 15-test run also passed the explicit snapshot inverse comparison.
The added once-only controls then produced 15 passed / 2 failed on that source;
the corrected run is recorded separately. Fresh independent review and final broader gates
are required before integration; this document does not claim coverage or full
release acceptance. Raw local results are under
`/private/tmp/focused-old-replace-all-results/`.
