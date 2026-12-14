# Provisional common DOM WPT variants

Planner implementation: `fc664efbe6b04c3a4e05021cba0c754617da670e`  
WPT revision: `e4262470e942d456c363f674c6b5eec749845aca`  
Common reviewed and routed: 388  
Variants with a known provisional host: 107

This is a route inventory, not an execution or conformance result. Results from the named hosts need confirmation. The other 281 common variants have no known adaptation in this planner; that does not certify their host behavior.

Planner reason labels mean:

- `split-window`: npm runs the fixture with a VM global separate from its runtime Window.
- `virtual-clock`: the host uses simulated timer tasks rather than real browser time.
- `preparsed-classic-document`: the fixture runs in a prepared document with a classic-host adaptation and suppressed reporter output.
- `staged-frame`: the native host stages limited frame or named-global behavior.
- `precreated-load-event`: a load event is created ahead of fixture execution.
- `synthetic-dom-content-loaded`: the host delivers a synthetic DOMContentLoaded event.
- `inert-image-document`: the host does not provide real image loading.
- `generated-title`: the host supplies and verifies the generated document title and records its error realm.
- `constructible-listener-guard` and `cancel-bubble-guard`: the exact fixture is instrumented to check callback delivery and assertion reporting.
- `custom-event-sentinel`, `init-event-assertion-probe`, `legacy-activation-sentinel`, and `src-element-assertion-probe`: a host-specific control checks that the fixture's listener path runs and reports assertions.


| WPT variant | Provisional host and reason |
| --- | --- |
| `/dom/abort/abort-signal-any.any.html` | `npm`: `split-window`; `browserEnv`: `virtual-clock` |
| `/dom/abort/timeout.any.html` | `npm`: `split-window`; `browserEnv`: `virtual-clock` |
| `/dom/events/AddEventListenerOptions-passive.any.html` | `browserEnv`: `virtual-clock` |
| `/dom/events/CustomEvent.html` | `npm`: `split-window`; `browserEnv`: `custom-event-sentinel` |
| `/dom/events/Event-cancelBubble.html` | `npm`: `cancel-bubble-guard`; `browserEnv`: `cancel-bubble-guard` |
| `/dom/events/Event-constructors.any.html` | `npm`: `generated-title`; `browserEnv`: `generated-title` |
| `/dom/events/Event-dispatch-bubbles-false.html` | `npm`: `split-window` |
| `/dom/events/Event-dispatch-bubbles-true.html` | `npm`: `split-window` |
| `/dom/events/Event-dispatch-handlers-changed.html` | `npm`: `split-window` |
| `/dom/events/Event-dispatch-multiple-cancelBubble.html` | `npm`: `split-window` |
| `/dom/events/Event-dispatch-multiple-stopPropagation.html` | `npm`: `split-window` |
| `/dom/events/Event-dispatch-omitted-capture.html` | `npm`: `split-window` |
| `/dom/events/Event-dispatch-order-at-target.html` | `npm`: `split-window`; `browserEnv`: `preparsed-classic-document` |
| `/dom/events/Event-dispatch-order.html` | `npm`: `split-window`; `browserEnv`: `synthetic-dom-content-loaded` |
| `/dom/events/Event-dispatch-reenter.html` | `npm`: `split-window` |
| `/dom/events/Event-dispatch-target-moved.html` | `npm`: `split-window` |
| `/dom/events/Event-dispatch-target-removed.html` | `npm`: `split-window` |
| `/dom/events/Event-dispatch-throwing.html` | `npm`: `split-window` |
| `/dom/events/event-global-replaceable.html` | `npm`: `split-window` |
| `/dom/events/event-global-set-before-handleEvent-lookup.window.html` | `npm`: `split-window` |
| `/dom/events/Event-init-while-dispatching.html` | `npm`: `split-window`; `browserEnv`: `init-event-assertion-probe` |
| `/dom/events/Event-initEvent.html` | `npm`: `split-window`; `browserEnv`: `init-event-assertion-probe` |
| `/dom/events/event-src-element-nullable.html` | `npm`: `src-element-assertion-probe`; `browserEnv`: `src-element-assertion-probe` |
| `/dom/events/Event-stopImmediatePropagation.html` | `npm`: `split-window` |
| `/dom/events/Event-subclasses-constructors.html` | `npm`: `split-window`; `browserEnv`: `preparsed-classic-document` |
| `/dom/events/EventListener-handleEvent-not-callable-after-caught-exception.html` | `npm`: `split-window` |
| `/dom/events/EventTarget-add-listener-platform-object.html` | `npm`: `split-window` |
| `/dom/events/EventTarget-constructible.any.html` | `npm`: `constructible-listener-guard`; `browserEnv`: `constructible-listener-guard` |
| `/dom/events/EventTarget-window-constructor.html` | `npm`: `split-window` |
| `/dom/events/legacy-pre-activation-behavior.window.html` | `npm`: `legacy-activation-sentinel`; `browserEnv`: `legacy-activation-sentinel` |
| `/dom/events/non-cancelable-when-passive/synthetic-events-cancelable.html` | `npm`: `split-window` |
| `/dom/interface-objects.html` | `npm`: `split-window`; `browserEnv`: `precreated-load-event` |
| `/dom/nodes/Attr-prefix-xhtml.xhtml` | `npm`: `split-window` |
| `/dom/nodes/case.html` | `npm`: `preparsed-classic-document`; `browserEnv`: `preparsed-classic-document` |
| `/dom/nodes/Document-constructor-xml.xml` | `npm`: `split-window` |
| `/dom/nodes/Document-constructor.html` | `npm`: `preparsed-classic-document` |
| `/dom/nodes/Document-createCDATASection-xhtml.xhtml` | `npm`: `split-window` |
| `/dom/nodes/Document-createEvent-touchevent.window.html` | `npm`: `split-window` |
| `/dom/nodes/Document-createProcessingInstruction-xhtml.xhtml` | `npm`: `split-window` |
| `/dom/nodes/Document-createTreeWalker.html` | `npm`: `preparsed-classic-document` |
| `/dom/nodes/Document-getElementsByTagName-xhtml.xhtml` | `npm`: `split-window` |
| `/dom/nodes/DOMImplementation-createDocument.html` | `npm`: `preparsed-classic-document`; `browserEnv`: `preparsed-classic-document` |
| `/dom/nodes/DOMImplementation-createHTMLDocument.html` | `npm`: `preparsed-classic-document`; `browserEnv`: `preparsed-classic-document` |
| `/dom/nodes/Element-childElement-null-xhtml.xhtml` | `npm`: `split-window` |
| `/dom/nodes/Element-childElementCount-dynamic-add-xhtml.xhtml` | `npm`: `split-window` |
| `/dom/nodes/Element-childElementCount-dynamic-remove-xhtml.xhtml` | `npm`: `split-window` |
| `/dom/nodes/Element-childElementCount-nochild-xhtml.xhtml` | `npm`: `split-window` |
| `/dom/nodes/Element-childElementCount-xhtml.xhtml` | `npm`: `split-window` |
| `/dom/nodes/Element-classlist.html` | `npm`: `preparsed-classic-document` |
| `/dom/nodes/Element-firstElementChild-namespace-xhtml.xhtml` | `npm`: `split-window` |
| `/dom/nodes/Element-firstElementChild-xhtml.xhtml` | `npm`: `split-window` |
| `/dom/nodes/Element-lastElementChild-xhtml.xhtml` | `npm`: `split-window` |
| `/dom/nodes/Element-matches-active-pseudo-class.html` | `browserEnv`: `preparsed-classic-document` |
| `/dom/nodes/Element-nextElementSibling-xhtml.xhtml` | `npm`: `split-window` |
| `/dom/nodes/Element-previousElementSibling-xhtml.xhtml` | `npm`: `split-window` |
| `/dom/nodes/Element-siblingElement-null-xhtml.xhtml` | `npm`: `split-window` |
| `/dom/nodes/getElementsByClassName-10.xml` | `npm`: `split-window` |
| `/dom/nodes/getElementsByClassName-11.xml` | `npm`: `split-window` |
| `/dom/nodes/moveBefore/moveBefore-dir.html` | `npm`: `split-window`; `browserEnv`: `staged-frame` |
| `/dom/nodes/moveBefore/moveBefore-lang.html` | `npm`: `split-window`; `browserEnv`: `staged-frame` |
| `/dom/nodes/moveBefore/mutation-observer-moved-subtree.window.html` | `npm`: `split-window`; `browserEnv`: `virtual-clock` |
| `/dom/nodes/MutationObserver-callback-order.window.html` | `npm`: `split-window`; `browserEnv`: `virtual-clock` |
| `/dom/nodes/MutationObserver-takeRecords.html` | `npm`: `preparsed-classic-document`; `browserEnv`: `virtual-clock` |
| `/dom/nodes/MutationObserver-transient-registered-observers.window.html` | `npm`: `split-window`; `browserEnv`: `virtual-clock` |
| `/dom/nodes/Node-childNodes.html` | `npm`: `preparsed-classic-document` |
| `/dom/nodes/Node-compareDocumentPosition.html` | `npm`: `preparsed-classic-document`; `browserEnv`: `preparsed-classic-document` |
| `/dom/nodes/Node-contains-xml.xml` | `npm`: `split-window`; `browserEnv`: `preparsed-classic-document` |
| `/dom/nodes/Node-contains.html` | `npm`: `preparsed-classic-document`; `browserEnv`: `preparsed-classic-document` |
| `/dom/nodes/Node-insertBefore.html` | `npm`: `preparsed-classic-document` |
| `/dom/nodes/Node-lookupPrefix.xhtml` | `npm`: `split-window` |
| `/dom/nodes/Node-nodeName-xhtml.xhtml` | `npm`: `split-window` |
| `/dom/nodes/Node-properties.html` | `npm`: `preparsed-classic-document`; `browserEnv`: `preparsed-classic-document` |
| `/dom/nodes/Node-replaceChild.html` | `npm`: `preparsed-classic-document` |
| `/dom/nodes/ParentNode-querySelector-multiple-attributes-xml.xhtml` | `npm`: `split-window` |
| `/dom/nodes/ParentNode-querySelector-scope-numeric-id.xhtml` | `npm`: `split-window` |
| `/dom/nodes/ParentNode-querySelector-underscore-local-name.xhtml` | `npm`: `split-window` |
| `/dom/nodes/ParentNode-querySelectorAll-removed-elements.html` | `npm`: `inert-image-document`; `browserEnv`: `inert-image-document` |
| `/dom/nodes/ProcessingInstruction-literal-1.xhtml` | `npm`: `split-window` |
| `/dom/observable/tentative/observable-catch.any.html` | `npm`: `virtual-clock`; `browserEnv`: `virtual-clock` |
| `/dom/observable/tentative/observable-every.any.html` | `npm`: `virtual-clock`; `browserEnv`: `virtual-clock` |
| `/dom/observable/tentative/observable-find.any.html` | `npm`: `virtual-clock`; `browserEnv`: `virtual-clock` |
| `/dom/observable/tentative/observable-first.any.html` | `npm`: `virtual-clock`; `browserEnv`: `virtual-clock` |
| `/dom/observable/tentative/observable-last.any.html` | `npm`: `virtual-clock`; `browserEnv`: `virtual-clock` |
| `/dom/observable/tentative/observable-reduce.any.html` | `npm`: `virtual-clock`; `browserEnv`: `virtual-clock` |
| `/dom/observable/tentative/observable-take.any.html` | `npm`: `virtual-clock`; `browserEnv`: `virtual-clock` |
| `/dom/ranges/Range-cloneRange.html` | `npm`: `preparsed-classic-document`; `browserEnv`: `preparsed-classic-document` |
| `/dom/ranges/Range-collapse.html` | `npm`: `preparsed-classic-document`; `browserEnv`: `preparsed-classic-document` |
| `/dom/ranges/Range-commonAncestorContainer.html` | `npm`: `preparsed-classic-document`; `browserEnv`: `preparsed-classic-document` |
| `/dom/ranges/Range-compareBoundaryPoints.html` | `npm`: `preparsed-classic-document`; `browserEnv`: `preparsed-classic-document` |
| `/dom/ranges/Range-comparePoint.html` | `npm`: `preparsed-classic-document`; `browserEnv`: `preparsed-classic-document` |
| `/dom/ranges/Range-in-shadow-after-the-shadow-removed.html?mode=closed` | `npm`: `preparsed-classic-document`; `browserEnv`: `preparsed-classic-document` |
| `/dom/ranges/Range-in-shadow-after-the-shadow-removed.html?mode=open` | `npm`: `preparsed-classic-document`; `browserEnv`: `preparsed-classic-document` |
| `/dom/ranges/Range-intersectsNode.html` | `npm`: `preparsed-classic-document`; `browserEnv`: `preparsed-classic-document` |
| `/dom/ranges/Range-isPointInRange.html` | `npm`: `preparsed-classic-document`; `browserEnv`: `preparsed-classic-document` |
| `/dom/ranges/Range-mutations-appendChild.html` | `npm`: `preparsed-classic-document`; `browserEnv`: `preparsed-classic-document` |
| `/dom/ranges/Range-mutations-appendData.html` | `npm`: `preparsed-classic-document`; `browserEnv`: `preparsed-classic-document` |
| `/dom/ranges/Range-mutations-insertBefore.html` | `npm`: `preparsed-classic-document`; `browserEnv`: `preparsed-classic-document` |
| `/dom/ranges/Range-mutations-insertData.html` | `npm`: `preparsed-classic-document`; `browserEnv`: `preparsed-classic-document` |
| `/dom/ranges/Range-mutations-removeChild.html` | `npm`: `preparsed-classic-document`; `browserEnv`: `preparsed-classic-document` |
| `/dom/ranges/Range-mutations-replaceChild.html` | `npm`: `preparsed-classic-document`; `browserEnv`: `preparsed-classic-document` |
| `/dom/ranges/Range-mutations-splitText.html` | `npm`: `preparsed-classic-document`; `browserEnv`: `preparsed-classic-document` |
| `/dom/ranges/Range-set.html` | `npm`: `preparsed-classic-document`; `browserEnv`: `preparsed-classic-document` |
| `/dom/ranges/tentative/OpaqueRange-unsupported-elements.html` | `browserEnv`: `preparsed-classic-document` |
| `/dom/traversal/NodeIterator-removal.html` | `npm`: `preparsed-classic-document`; `browserEnv`: `preparsed-classic-document` |
| `/dom/traversal/NodeIterator.html` | `npm`: `preparsed-classic-document`; `browserEnv`: `preparsed-classic-document` |
| `/dom/traversal/TreeWalker.html` | `npm`: `preparsed-classic-document`; `browserEnv`: `preparsed-classic-document` |
| `/dom/window-extends-event-target.html` | `npm`: `split-window` |
