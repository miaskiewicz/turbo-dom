# Rust document names and clone base

The bounded decisions preserve pinned Chrome 158 in default mode and use current DOM/HTML algorithms in spec mode.

`create-document-qualified-name` / direct `create-document-first-colon-remainder`: https://dom.spec.whatwg.org/#validate-and-extract . Current validation retains the entire local name after the first colon. Chrome 158 instead splits strictly and discards later parts. `f:o:o` creates localName `o` in Chrome and `o:o` in spec; `f::oo` throws in Chrome and succeeds with a namespace in spec. Namespace binding rules and argument/doctype conversion order stay intact. The policy reads the real implementation owner document. It does not change createElementNS or setAttributeNS.

`xml-document-clone-base` / direct `xml-document-shallow-clone-base`: https://dom.spec.whatwg.org/#concept-node-clone . Current document cloning copies its effective base URL into a private base URL override; HTML base elements still take priority: https://html.spec.whatwg.org/multipage/urls-and-fetching.html#document-base-url . Chrome 158 drops that override for a shallow XHTML clone. Only spec XML document clones receive the new override; Chrome and HTML document cloning retain their prior paths.

The direct oracle is `harness/dom-wpt/oracles/rust-document-strict-chrome158.json`, derived explicitly from untouched normal-wrapper output `test/fixtures/rust-document-strict-chrome158.json`. Probe and collector were independently source-reviewed; their hashes and exact browser pin are retained. The 17 custom rows are bounded observations, not full API or platform certification. No WPT source/assertion or V8 fork is changed.
