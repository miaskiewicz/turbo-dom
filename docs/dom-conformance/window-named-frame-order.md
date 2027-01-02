# Named child Window order

`window-named-frame-order` is the direct control for duplicate child Window
names. The [HTML named access algorithm](https://html.spec.whatwg.org/multipage/nav-history-apis.html#named-access-on-the-window-object)
selects the first matching container in DOM tree order. Strict native lookup
uses that order. Pinned Chrome158 retains navigable order after moving the
second matching iframe before the first, for both `moveBefore` and
`insertBefore`. Chrome mode preserves the independently observed context order.
The [pinned oracle](../../harness/dom-wpt/oracles/window-named-frame-order-chrome158.json)
retains the full source hashes, exact executable hash and separate strict result.

An iframe's name attribute seeds a new context's target name. Later attribute
edits do not rename the existing context. A genuine child `window.name` setter
updates its private target state. Removing/reinserting a frame creates a new
context and retires the old target name. The parent lookup uses the same real
Window provider as `contentWindow`; page getters cannot replace that provider.

This decision applies to native child contexts. The npm blank-frame WPT host
proves basic child Window identity; it does not claim the full native target-name
and context-order control matrix. Element-ID matches and collections retain
their existing tree order in both profiles. No additional DOM-only WPT variants
are counted by this direct control.
