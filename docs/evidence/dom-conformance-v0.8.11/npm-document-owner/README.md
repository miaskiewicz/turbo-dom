# npm document owner

The DOM [ownerDocument getter](https://dom.spec.whatwg.org/#dom-node-ownerdocument) returns null for a Document. The runtime keeps a document's internal owner pointing to itself for tree operations, while the public getter now returns null for that case. Child nodes still expose their owning Document. This applies in both modes and follows Chrome 158.

The original pinned `dom/nodes/Node-properties.html` and its resource closure were replayed in both npm modes. Each replay retained all 726 named subtests and fixed the same three baseline failures: `document.ownerDocument`, `foreignDoc.ownerDocument`, and `xmlDoc.ownerDocument`. No statuses differ from the retained pinned Chrome report for this variant. The replay has actual mode receipts and checks the named inventory and resources. These are targeted local results; they do not certify the full battery or host adapter.

`raw-proof.json.gz` contains worker results, resource hashes, mode receipts, baseline identity and parser build log. `manifest.json` hashes every packed file. To repeat, run `run-targeted.mjs REPO WPT NEW_OUTPUT_DIR` with the pinned WPT checkout and the local parser addon.

The first full gate exposed label-index code that used the public `ownerDocument` as an internal owner and a private-owner test that assumed both were equal for documents. The fix now uses the private owner for the index and checks the private/public distinction explicitly. The initial failing log is retained in the archive; the focused label and private-parent tests pass after correction.

Independent review found a CSS selector context regression after the initial fix: a Document scope root no longer appeared to share its own document with a child. The follow-up treats a Document root as its own internal selector owner, and clone dispatch also keeps the private document owner. It adds same-document and foreign-document CSS scope checks. `raw-proof-v4.json.gz` and `manifest-v4.json` retain the repeat WPT runs after this follow-up; the same three subtests pass in each mode.
