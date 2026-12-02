# Native CSS assembly validation ancestry cost

Second adversarial review, frozen source `9a2da9ac68c51446264779deb7937cc20e231d9c`.

`Graph::parse` called `Graph::path` independently for every stored node. A valid
1,024-node chain therefore performed 524,800 parent reads during installation,
before the later resolve request's target/path limits applied. The deterministic
new regression was RED on that implementation (524,800 versus 1,024).

Validation now records temporary visiting/proven states for the immutable graph.
Each node's parent is read once; completed suffixes are reused across starting
nodes. Starting-node order remains ascending, and a visiting state still rejects
a cycle. These states exist only during validation and do not authorize any
subsequent DOM/cache reuse or change any resource/token policy.

Both forward- and backward-parent 1,024-node chains now perform exactly 1,024
parent reads. Exhaustive three-node graphs with parents chosen from document,
all three nodes, or a missing node (125 graphs, scrambled input order) preserve
the original first error or success. Explicit failed replacements preserve the
prior token/result. Existing limit, retention, disposal, and owner inverses pass.

Validation: 165 Rust parser/CSS-backend unit tests; 30 CSS wire Node tests;
16 actual N-API assembly/retention tests against a freshly built isolated debug
addon, including deep graph install, cycle/missing-parent failed replacement,
zero target budget, foreign owner, replacement token, and disposal. Strict
all-target Clippy passed with `napi-bind,css-backend`. A no-export
`css-backend`-only production Clippy invocation first failed on existing unused
export internals; the actual N-API feature graph passed. No floor was changed.

Local receipt `/private/tmp/dom-088-review2-perf-receipt.json` records the addon
and source hashes plus RED/GREEN/host logs. This proves bounded ancestry work,
not an end-to-end speed improvement. Tree-map lookups still cost O(log N); the
number of parent reads and temporary validation entries is O(N).
