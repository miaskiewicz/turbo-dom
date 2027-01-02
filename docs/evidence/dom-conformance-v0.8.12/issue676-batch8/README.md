# #676 current-source triage: eighth original batch

Source552ce1b719153996254d3466c2b41fe477d7d997 adds only the preceding metadata
to stable enumeration repair7e3b924e6. All before/after source and addon guards
pass. No production edit, native build, original assertion change, issue edit
or new DOM expansion credit occurs.

| Original variant | Fresh Chrome IDs |
|---|---:|
| dom/events/AddEventListenerOptions-passive.any.js | 5 |
| dom/events/CustomEvent.html | 3 |
| dom/events/Event-dispatch-bubble-canceled.html | 1 |
| dom/events/Event-dispatch-bubbles-false.html | 5 |
| dom/events/Event-dispatch-bubbles-true.html | 5 |
| dom/events/Event-dispatch-click.tentative.html | 6 |
| dom/events/Event-dispatch-detached-click.html | 2 |
| dom/events/Event-dispatch-detached-input-and-change.html | 12 |
| dom/events/Event-dispatch-handlers-changed.html | 1 |
| dom/events/Event-dispatch-listener-order.window.js | 1 |
| dom/events/Event-dispatch-multiple-cancelBubble.html | 1 |
| dom/events/Event-dispatch-multiple-stopPropagation.html | 1 |

Fresh pinned Chrome158 and all native/WASM ×Chrome/spec lanes have43 original
rows:41PASS and2shared rawFAIL. Every historical/fresh ordered name and every
current status matches exactly. All60 reports complete with exact resource
bytes, child exits and actual trusted profile evidence. No unsupported file
or product-only result mismatch is hidden.

The two shared failures are the tentative click-dispatch morph rows:
`checkbox morphed into another type should not mutate checked state` and
`radio morphed into another type should not steal the existing checked state`.
Fresh Chrome and every npm mode/backend fail both with expected false, got
true. The full raw rows/messages remain intact. This packet does not invent a
strict expected-failure rule, claim those tentative assertions are normative,
or silently fix a shared browser result. A current-standard conclusion would
need its own scoped analysis. No other mismatch appears in this batch.

Existing classic/split-Window/owned-Window host classifications stay explicit
where the approved harness marks them provisional. This is not a full browser
Window assertion. The separate default-WASM strict-call and native strict
own-key order limits remain documented; these event rows do not erase them.

Frozen401 triage now accounts for88 variants, with313 unaccounted. This is not
whole401 acceptance. Exact runtime source per packet remains visible; prior
source-scoped results are not relabeled as this HEAD.
