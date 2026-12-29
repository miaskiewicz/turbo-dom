# #676 current-source triage: fifth original batch

Source10435d721c81f63931def9c05826e5835369dd1b adds only the preceding metadata
packet to stable XML repair bf4f16d7d. Runtime bytes and all before/after source
and addon guards are exact. No native build, original assertion edit, issue
change or new DOM expansion credit occurs.

| Original variant | Fresh Chrome IDs |
|---|---:|
| dom/events/Event-cancelBubble.html | 8 |
| dom/events/Event-defaultPrevented-after-dispatch.html | 2 |
| dom/events/Event-defaultPrevented.html | 8 |
| dom/events/Event-stopImmediatePropagation.html | 1 |
| dom/events/Event-dispatch-order-at-target.html | 5 |
| dom/events/Event-dispatch-target-removed.html | 1 |
| dom/events/Event-dispatch-target-moved.html | 1 |
| dom/events/Event-dispatch-reenter.html | 1 |
| dom/events/Event-dispatch-throwing.html | 2 |
| dom/events/Event-init-while-dispatching.html | 5 |
| dom/events/Event-initEvent.html | 12 |
| dom/events/Event-propagation.html | 7 |

Fresh pinned Chrome158 has53 original rows:50PASS and3 rawFAIL. All historical
ordered names match. Both native and WASM Chrome modes retain exactly those
same names/statuses, including all3 raw failures. Both strict modes have53PASS.
The three differences are the EventTarget, Window and MessagePort AT_TARGET
listener-order rows in Event-dispatch-order-at-target.html. Existing explicit
`standalone-eventtarget-order` profile metadata maps these exact originals:
strict uses capture-before-bubble, while measured Chrome uses registration
order. The strict passes are not new failures or invented XPASS. All raw
messages, original resources, complete callbacks, child exits and actual
trusted mode evidence remain in the packet. There is no unsupported variant
or new runtime mismatch in this batch; host classifications remain provisional
where the existing harness says so.

Current-source triage now accounts for52 of the same frozen401 variants, with
349 remaining. This is not full401 acceptance. The separate DOMParsing
namespace failures and npm XHTML Window-host limit remain visible; no broader
serializer pass is implied. The packet preserves all60 reports, original
names/statuses, Node/ABI/parser/addon identities and source guards.
