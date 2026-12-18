# Document replace-all validity

The `document-replace-all-validity` profile decision controls validation of a
Document's new children during `replaceChildren()`. The DOM
[replace-all algorithm](https://dom.spec.whatwg.org/#concept-node-replace-all)
validates the resulting replacement tree. Existing children that will be
removed do not make a single replacement element or doctype invalid.

The direct control `document-replace-all-validity` tests an element, a fragment
containing one element, and a doctype against a Document that already has a
doctype and root element. The reviewed collector records Chrome 158.0.8127.88
throwing `HierarchyRequestError` in all three cases. Its exact source and binary
hashes are retained in
[`document-replace-all-chrome-158.json`](../../harness/dom-wpt/oracles/document-replace-all-chrome-158.json).

The Chrome profile retains those exceptions. The spec profile replaces the old
children with the valid replacement. Failed Chrome validation leaves the old
Document unchanged. The npm regression test covers all three cases in both
profiles.

The pinned WPT `dom/nodes/ParentNode-replaceChildren.html` reports the same three
raw failures in the fresh Chrome control. That source stays outside the added
50-case selection; its failures must not be relabeled as raw passes.
