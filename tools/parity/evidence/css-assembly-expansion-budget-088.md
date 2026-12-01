# Native CSS assembly expansion budget

Third adversarial review, base `402e2eb4f96387237f9f945d80f5d82aeb517248`.

The visiting/proven graph-validation algorithm preserves the original first
path error and reads each parent once. No new defect was found in that algorithm.
An adjacent request-expansion defect was confirmed: a retained 1,024-node chain
with an admitted target count and `pathNodes: 0` cloned 1,023 contexts and built
all suffix paths before the resolver rejected its first target. The causal
clone-count regression failed on the original source (1,023 versus 1).

Expansion now stops after constructing the first target that necessarily fails
the existing cumulative path/input budget. That target stays in the request:
the resolver still executes its global matching checks and all earlier
per-target usage, route and style checks before returning the original error.
The complete requested target count is checked before any truncation. No
validation or owner/token check is removed, and no budget is changed.

The shared context is measured once using the existing UTF-16 accounting;
subsequent expansion checks use checked scalar additions and inline lengths.
The zero-path and zero-input cases now each clone one context and copy two path
units. The original complete 1,024-target suffix expansion contains 525,824 path
units. Valid requests still construct their complete chain. This is a
deterministic rejected-request allocation/work improvement, not a latency claim.

Validation: 167 parser/CSS Rust unit tests; 28 fresh-addon assembly, matching,
lifetime and wire tests; strict all-target Clippy with `css-backend,napi-bind`;
changed Rust functions pass CC <= 9. There are 56 full-vs-assembled differential
cases for both wire results and native state (112 comparisons), including
malformed initial CSS, computation/routing/inline errors, UTF-16 context,
zero/exact/maximum scalar limits. Existing cycle/missing-parent failed
replacement, disposal, owner/token and cache-budget inverses remain green.
Actual N-API deep-graph tests reject both small budgets in both result APIs and
retain the prior successful result afterward.

Fresh debug addon SHA-256:
`6f7346dd1f0c46f5d92e8b4519bda2cca86198ba5eb0eb63bdc6d295b4bc9a8f`.
Local logs: `/private/tmp/dom-review3-css-{rust,node,clippy}.log`.
This does not impose a new JSON-wire cap, change payload-only retention metrics,
or remove the linear target-ancestry walk and vector reservation. A caller that
explicitly admits a large valid expansion still pays its requested work.
