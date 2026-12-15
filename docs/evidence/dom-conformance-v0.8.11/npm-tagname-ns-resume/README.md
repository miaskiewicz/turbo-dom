# npm namespace tag lookup

`Element.getElementsByTagNameNS` and `Document.getElementsByTagNameNS`
were missing on release `628a4e540`. The focused original WPT fixtures at
`e4262470e942d456c363f674c6b5eec749845aca` show 30 failures before this
change and 30 passes after it (14 Document, 16 Element). The retained reports
include each fixture and helper hash, source state, and loaded addon hashes.

The new methods match exact namespace URI and case-sensitive local name,
normalize the empty namespace to null, support either wildcard, omit the
context element, and return live HTMLCollections. An iterative walk handles
deep trees; a cache uses the private global mutation counter so repeated
collection reads avoid repeated traversal. Conversion checks and
adoption liveness also have direct tests. Traversal uses the captured child
method and private element namespace, while retaining the existing runtime
node storage model. These results do not claim that public tree storage is
hardened against author mutation. No host routing or aliases changed.

The addon is reused from the current release checkout: no Rust changes are
part of this fix. The baseline reports include concurrent unrelated Range
host changes in source-state diagnostics. The two selected fixtures are
ordinary synchronous DOM tests and do not use that host.

Run each focused fixture with:

```sh
node harness/dom-wpt/battery-run.mjs --execute --wpt /private/tmp/wpt-e4262470 --engine npm --only /dom/nodes/Document-getElementsByTagNameNS.html
node harness/dom-wpt/battery-run.mjs --execute --wpt /private/tmp/wpt-e4262470 --engine npm --only /dom/nodes/Element-getElementsByTagNameNS.html
```
