# npm Fragment ID lookup

`DocumentFragment.getElementById` was missing. The six original cases in
`dom/nodes/DocumentFragment-getElementById.html` at pinned WPT
`e4262470e942d456c363f674c6b5eec749845aca` fail before this fix, and pass
after it. Pinned Chrome 158 also passes all six cases. Retained reports
include the fixture and resource hashes, source state, and loaded binary
hashes. No routing or aliases changed.

The new method checks the Fragment brand before converting its argument,
finds the first null-namespace ID in tree order, and ignores empty IDs. Its
iterative walk avoids the call stack limit and returns as soon as it finds
a match. A shared Chrome probe checks brands, argument conversion and
mutation during conversion, namespaced ID attributes, and shadow/template
bounds. A separate direct test searches a 6,000-level parsed template tree.

This change is scoped to the new Fragment method, including borrowing that
method on a ShadowRoot. The existing ShadowRoot own method is untouched.
Captured traversal and attribute methods avoid public method overrides;
the runtime's existing exposed tree and attribute storage model remains
outside this claim.

`bench.mjs` measures scalar first/last/missing-ID lookups on 100, 1,000, and
2,000 flat children, against the existing ShadowRoot lookup on the same
tree. The retained seven-round medians show linear last/miss cost, about
0.026 ms at 2,000 nodes versus 0.023 ms for the old ShadowRoot reference.
First-match time stays about 0.0001 ms. Fragment had no baseline method.
No speed threshold is asserted. Run with:

```sh
node docs/evidence/dom-conformance-v0.8.11/npm-fragment-id-resume/bench.mjs
node harness/dom-wpt/battery-run.mjs --execute --wpt /private/tmp/wpt-e4262470 --engine npm --only /dom/nodes/DocumentFragment-getElementById.html
```
