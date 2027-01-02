# #676 current-source triage: sixth original batch and fallback boundary

Source554972ec60fb798a0f36db0325013ab98c40d8cb adds preceding metadata only;
runtime bytes remain stable XML repair bf4f16d7d. All before/after source and
addon guards pass. No production edit, native build, original assertion change,
issue change or new DOM expansion credit occurs. Further rolling capture is
paused for this exact boundary review.

| Original variant | Fresh Chrome IDs |
|---|---:|
| dom/collections/HTMLCollection-delete.html | 4 |
| dom/collections/HTMLCollection-empty-name.html | 7 |
| dom/collections/HTMLCollection-iterator.html | 6 |
| dom/collections/HTMLCollection-own-props.html | 8 |
| dom/collections/HTMLCollection-supported-property-indices.html | 7 |
| dom/collections/HTMLCollection-supported-property-names.html | 6 |
| dom/collections/namednodemap-supported-property-names.html | 3 |
| dom/nodes/attributes-namednodemap.html | 8 |
| dom/attributes-are-nodes.html | 4 |
| dom/nodes/Element-setAttributeNodeNS.html | 3 |
| dom/nodes/Attr-prefix.html | 6 |
| dom/nodes/Node-cloneNode-svg.html | 4 |

Fresh pinned Chrome158 and default native Chrome mode each retain63PASS and
3rawFAIL across66 original rows. Both strict configurations have66PASS. The
three Element-setAttributeNodeNS rows are the existing explicit
`attribute-node-prefix` standard-versus-Chrome decision. Those raw failures
and strict passes are unchanged and are not rewritten.

Default WASM Chrome mode has58PASS and8rawFAIL. Five extra executed failures
remain raw FAIL: two strict indexed writes in HTMLCollection-own-props,
two strict indexed writes in supported-property-indices, and one existing
named-property Object.defineProperty call in supported-property-names. Every
configuration retains all exact original names and complete callbacks, with
trusted mode evidence and no unsupported file/load error. A failing executed
row is not relabeled UNSUPPORTED merely because its semantics require a host.

## Bounded independent direct proof

The unchanged allowlisted72-row V2 collection probe was freshly recorded with
pinned Chrome158. Four separate Node26.11/ABI147 processes execute identical
probe bytes using public default native/WASM ×Chrome/spec options. Private
wrapper identity proves native wrappers in native-parser lanes and JS wrappers
in WASM lanes. WASM loads zero native addons. Exact native-module hashes and
current Node executable hashes remain in each result.

Native Chrome matches every fresh Chrome row,72/72. Chrome Reflect.set on an
existing or absent index returns true, while strict assignment throws genuine
TypeError. Similarly, Chrome Reflect.defineProperty returns true for readonly
properties while Object.defineProperty throws. The existing native backend
uses genuine V8 ShouldThrowOnError to preserve that distinction. A JavaScript
Proxy trap receives no strict/throwing-call bit; returning true preserves the
quiet result but prevents the engine's strict-write throw. Returning false
can preserve the strict throw but changes the quiet Reflect result. This is
the already explicit `htmlcollection-native-mutation-quirks` availability
limit, also asserted in the existing fallback unit test. It is not evidence
for a new V8 fork or a new shipping runtime regression. Both strict-profile
hosts use standard false/throw semantics for these readonly operations.

Default WASM Chrome has33 structural differences across the full72-row direct
control, retained without filtering. Ten direct rows also expose ordinary
expando key ordering differing between the native and JS hosts, including in
strict mode: actual Chrome/native order is indexed,ordinary-expando,named;
JS order is indexed,named,ordinary-expando. That is a separate order/profile question. Web IDL3.9.6 requires visible
supported names before ordinary strings and symbols, so the existing JS strict
order follows that algorithm. Native strict currently retains Chrome order.
A separately reviewed27-row control now measures symbols and prototype
collisions; its source proposal remains pending. No fix or universal limitation
is asserted for this order question here.

The user-accepted #671 qualified-native exactness does not convert these
executed default-WASM failures into passes. #682's separate practical SDK
receiver-hook deferral concerns more complex inherited receiver/brand paths;
this batch's five failures need the already existing native throwing bit,
not that missing hook. No compatibility scope is silently broadened.

Current-source triage now accounts for64 of the same frozen401 variants, with
337 unaccounted. #676 remains open. The packet preserves all60 WPT reports,
all four fresh72-row npm controls, the fresh Chrome oracle, source traces and
all raw names/statuses/messages. No full401 or portable exactness claim.
