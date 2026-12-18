# Qualified attribute lookup

The `attribute-null-namespace-priority` decision records a narrower Chrome rule
than its original name suggests. The DOM
[get-attribute-by-name algorithm](https://dom.spec.whatwg.org/#concept-element-attributes-get-by-name)
chooses the first matching qualified name in the attribute list.

Pinned Chrome 158.0.8127.88 prefers an unprefixed local-name match over an earlier
prefixed match. A foreign `p:x` attribute followed by a plain literal `p:x`
attribute therefore returns the plain value. When both attributes are
unprefixed, a foreign `x` followed by a plain `x` retains list order and returns
the foreign value. This applies to `getAttribute`, `getAttributeNode`,
`setAttribute`, and `removeAttribute`.

The direct control `attribute-null-namespace-priority` and its full sixteen-row
matrix are retained in
[`attribute-qualified-lookup-chrome-158.json`](../../harness/dom-wpt/oracles/attribute-qualified-lookup-chrome-158.json).
The reviewed collector checks the exact Chrome executable and version before
recording both insertion orders and all four operations. The older
[`attr-prefix-chrome-158.json`](../../harness/dom-wpt/oracles/attr-prefix-chrome-158.json)
remains unchanged and still proves the prefixed-name exception.

The Chrome profile uses this scoped local-name priority. The spec profile
always follows first-list-match order. The unprefixed collision in pinned WPT
`dom/nodes/attributes.html`, subtest “First set attribute is returned with mapped
attribute set later”, passes in fresh Chrome and both runtime profiles. Its
passing behavior does not erase the distinct prefixed-name exception.
