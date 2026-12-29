# #676 current-source triage: sixteenth original batch

Source60935f89935b303df1c25624939257d2d4e1044a adds prior metadata only to
stable enumeration repair7e3b924e6. All before/after source and addon guards
pass. No production edit, native build, original assertion change, issue edit
or new DOM expansion credit occurs.

| Original variant | Fresh Chrome IDs |
|---|---:|
| dom/events/Event-dispatch-omitted-capture.html | 1 |
| dom/events/Event-dispatch-other-document.html | 1 |
| dom/events/event-global-set-before-handleEvent-lookup.window.js | 1 |
| dom/events/Event-isTrusted.any.js | 1 |
| dom/events/event-src-element-nullable.html | 1 |
| dom/events/EventListenerOptions-capture.html | 4 |
| dom/events/EventTarget-constructible.any.js | 3 |
| dom/events/window-composed-path.html | 1 |
| dom/historical.html | 80 |
| dom/interface-objects.html | 23 |
| dom/window-extends-event-target.html | 3 |
| dom/xpath-result-single-node-value-nullable.html | 1 |

Fresh pinned Chrome158 and both native/WASM Chrome modes have120 original
rows:116PASS and4rawFAIL. Every historical and fresh ordered name matches.
Both strict modes have120PASS. All60 reports complete with exact resource
bytes, child exits and actual trusted profile evidence. No unsupported file
or product-only mismatch occurs.

The four historical-feature rows require removal of DOMError, xmlEncoding,
xmlStandalone and xmlVersion. Measured Chrome still exposes them, and Chrome
npm intentionally retains those raw failures. Strict omits them under existing
`legacy-domerror` and `legacy-document-xml-properties` profile decisions.
Every raw message and strict pass is retained. No expected status is rewritten.

Existing provisional host classifications remain explicit; this is not full
browser Window or whole DOM IDL proof. The user-approved #683 native Node
interop/ancestry deferral is separate; these23 interface-object rows do not
claim the complete AbortSignal IDL contract fixed.

Frozen401 triage now accounts for184 unique variants, with217 unaccounted.
This is not whole401 acceptance. Exact runtime source per packet remains
visible. Existing shared failures, native strict own-key order gap and default
WASM availability/strict-call limits remain recorded in earlier packets.
