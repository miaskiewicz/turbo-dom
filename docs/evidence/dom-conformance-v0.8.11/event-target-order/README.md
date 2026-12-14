# Standalone EventTarget order: Chrome 158

`standalone-eventtarget-order` records one deliberate fallback-provider deviation. The [DOM dispatch algorithm](https://dom.spec.whatwg.org/#concept-event-dispatch) invokes capturing listeners before bubbling listeners at the target. For a standalone `EventTarget`, pinned Chrome for Testing 158.0.8127.88 instead invokes both in registration order, regardless of the event's bubbles flag. Both listeners report AT_TARGET.

The exact frozen test is `dom/events/Event-dispatch-order-at-target.html`, variant `/dom/events/Event-dispatch-order-at-target.html`, subtest `Listeners are invoked in correct order (AT_TARGET phase) on EventTarget`, at WPT revision `e4262470e942d456c363f674c6b5eec749845aca`. Its SHA-256 is `bd71385b4ba37db435e2abd4dfb2a1f63824e63ccba3e08d010abc812eb47e68`. Chrome's original WPT result remains a failure; the product intentionally retains Chrome's observed standalone ordering.

The direct oracle is `harness/dom-wpt/oracles/event-target-order-chrome-158.json`; its collector tests both registration orders and both bubbles values. It pins the collector and Chrome executable hashes. This evidence covers a standalone EventTarget only; it does not claim matching order for nodes, Window, MessagePort, propagated events, other browsers or later Chrome versions.
