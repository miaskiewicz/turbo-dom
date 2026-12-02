# Real iframe realm follow-up

The fallback in [`browser_env.js`](../../../crates/turbo-dom-browser-env/src/browser_env.js)
`makeFrameRealm` constructs a window-like object in the parent context. Its child
nodes are created by the parent document; its comment explicitly disclaims separate
realm and origin isolation. The missing `contentWindow.Node` cannot be fixed with a
parent constructor alias while claiming Chrome realm fidelity or origin security.
`iframe_second_realm_bridges_post_message_both_ways` tests that facade's messaging,
not independent JavaScript realms.

Existing producer primitives can support a real implementation, but do not yet wire
a DOM iframe to one. [`auxiliary_contexts.rs`](../../../crates/turbo-dom-browser-env/src/auxiliary_contexts.rs)
provides `install_nested`, navigation and retirement; [`auxiliary_window_proxy.rs`](../../../crates/turbo-dom-browser-env/src/auxiliary_window_proxy.rs)
provides managed contexts, WindowProxy hooks and access checks. They are exported
through [`host_internals.rs`](../../../crates/turbo-dom-browser-env/src/host_internals.rs).
`nested_sources_keep_parent_top_named_targets_and_fallback_urls_distinct` in
[`auxiliary_contexts.rs` tests](../../../crates/turbo-dom-browser-env/tests/auxiliary_contexts.rs)
exercises nested host contexts; it does not create an HTML iframe. The inline-handler
owner-realm regression in [`browser_env.rs`](../../../crates/turbo-dom-browser-env/src/browser_env.rs)
uses independently created V8 contexts and is likewise not an iframe wiring test.

A minimal implementation path is:

1. Add an explicit host seam keyed by owning document and iframe node for the actual
   connected browsing context. Cover parser-created and dynamically created frames;
   retain the existing standalone fallback explicitly until compatibility is migrated.
2. The host creates a managed V8 context, installs its independent native document,
   registers it as nested under the actual parent and runs init scripts once after
   identity is committed. Set origin/security tokens from the committed navigation;
   initial about:blank and srcdoc inherit only where sandbox policy permits. Expose
   the real WindowProxy and document through the element with native access checks.
3. Connect attachment, removal, navigation, srcdoc and teardown to context lifetime.
   Reuse the WindowProxy across navigation while replacing context/document, and
   synchronize origin checks before exposure. Retain or retire references according
   to Chrome evidence; preserve sandbox and cross-origin restrictions, and avoid
   leaking an old same-origin context after cross-origin replacement.
4. Supply real child-window, navigation and message host hooks. The existing test host
   records message admission only; it does not implement structured clone, delivery,
   frame event scheduling or a network actor. Preserve viewport/media/cascade behavior
   and test independently before migrating the fallback.

## Target Chrome Stable control matrix

Record fresh controls with the independently verified Stable binary and the existing
source-hashed/no-overwrite procedure; retain historical fixtures. These are proposed
cases, not measured outcomes or existing passing assertions.

| Case | Observations |
| --- | --- |
| Attached about:blank and srcdoc | Parent/child Node, Element, Document constructor and prototype identities; descriptors; `instanceof` in both realms; ownerDocument, defaultView, frameElement, parent and top; independent globals. |
| Node ownership | Child-created, imported and adopted nodes, constructor/prototype and `instanceof` behavior before and after adoption. |
| Lifecycle | Detached, insertion, removal, reinsertion, retained references and GC; parsed versus dynamically created frames; nested child frames. |
| Navigation | srcdoc and same-origin replacement preserve WindowProxy identity while replacing the document and constructors; retained old references and message ordering. |
| Isolation | Cross-origin and sandboxed opaque-origin reads and descriptor access, SecurityError behavior, parent and child access; use a real local two-origin server or sandbox, not forged security tokens. |
| Messaging | Real postMessage source/origin, target-origin handling, clone/transfer behavior and delivery across navigation/retirement. |

After implementation run the existing auxiliary-context and WindowProxy suites,
inline-handler owner-realm test, iframe viewport/media/cascade controls, species and
poisoning regressions and message-bridge regressions. A separate context passing in
isolation is insufficient evidence that DOM iframe lifecycle or consumer integration
is correct. No Chrome capture, implementation or compiler run was performed for this
note.
