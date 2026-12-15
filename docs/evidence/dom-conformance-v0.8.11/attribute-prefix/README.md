# attribute-node-prefix

The [DOM attribute replacement algorithm](https://dom.spec.whatwg.org/#concept-element-attributes-replace) replaces the old attribute in the element list; name lookup uses the new attribute's qualified name. The exact `Replacing an attribute prefix preserves name lookup order with namespacedFirst=false` subtest in `dom/nodes/Element-setAttributeNodeNS.html`, variant `/dom/nodes/Element-setAttributeNodeNS.html`, checks this.

Chrome for Testing 158 retains the old element slot name after `setAttributeNodeNS` replacement, while the replacement Attr reports its new name. The direct pinned control `harness/dom-wpt/oracles/attr-prefix-chrome-158.json`, collected by `scripts/attr-prefix-chrome-control.mjs`, covers both orderings, warm and cold Attr nodes, all four node attachment methods, value changes, removal, cloning, observer records and lone-surrogate values. Turbo DOM deliberately follows the observed Chrome behavior. This record does not claim parity for untested cases.

## attribute-null-namespace-priority

The [DOM qualified-name lookup algorithm](https://dom.spec.whatwg.org/#concept-element-attributes-get-by-name) chooses the first matching attribute. The exact direct case `attribute-null-namespace-priority` in `harness/dom-wpt/oracles/attr-prefix-chrome-158.json` puts a namespaced `p:x` before a null-namespace `p:x`. Chrome 158 instead selects the null-namespace value. The pinned control also checks both insertion orders and get, getAttributeNode, set, remove and has behavior; with only namespaced matches, Chrome uses the first. Turbo DOM deliberately follows this observed priority.
