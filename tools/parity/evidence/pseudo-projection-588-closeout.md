# #588 selector projection reentry audit

Audited source: `52ab5385876d9b4b07644f3835819b890ccd290f` (the stronger
follow-up graph, not release's initial `52db4ec4` guard alone). This audit adds no
runtime behavior, lifecycle checkpoint, retry, cache permission or budget change.
Integrate the stronger implementation and its tests before using this receipt to
close the issue. The earlier source-draft receipt remains historical evidence.

## Callout and intermediate-state audit

| Path | Guest entry / state boundary | Required validation already present |
| --- | --- | --- |
| Public selector arguments | `Symbol.toPrimitive`, `toString`, `valueOf` | Convert once, preserve a thrown value; `enter_node` resolves the actual receiver owner after conversion, before matching. Invalid receivers fail before conversion. |
| Popover and dialog rewriting | Native parsing, native state and structural paths; no successful-path guest call | Each complete stage is checked against the outer attempt receipt before another stage consumes its output. A later form/interest reaction invalidates all earlier paths. |
| Form candidate enumeration | Native enumeration, then `wrap` for each candidate (projection can deliver lifecycle work) | Receipt checks both before and after wrapping. No remaining enumerated raw handle is wrapped after invalidation. |
| Form classifier and transitive helpers | Captured classifier; captured form bridges and DOM accessors; internal queries/collections, private control flags, validation and option state | Captured intrinsics avoid author prototype callbacks. Native reads independently enter and validate each wrapper's actual owner/tree generation/liveness. The classifier may continue using safe wrappers after a reaction, but its entire answer is discarded if the receipt changed. No unvalidated classifier numeric handle is read as a current-tree node. |
| Form returned arrays | Indexed V8 reads can invoke an accessor in an abnormal host-replaced classifier | Receipt checked after every indexed access, owner checked before converting each wrapper to a handle, receipt checked again before any structural path construction. |
| Interest classifier | Candidate wrapping; captured private sources/targets hook; returned list indexed reads | Receipt after wrapping, hook and each indexed read; foreign-owner wrappers refused before handle use; receipt again before structural paths. Sources/targets use captured Set/Map iteration and own-index definition rather than author Array setters. |
| Interest/view-transition state writes | Private state changes may leave public selector stamps unchanged | Private monotonic volatile revision invalidates the synchronous attempt; it grants no cross-query reuse. Interest prewrite marker is a raw callback without owner decoding or lifecycle delivery. Existing public volatile-selector contract stays unchanged. |
| View-transition rewriting | Native parser/state/path construction; no successful-path guest call | Outer receipt check after the stage; active/type changes advance the private volatile revision. |
| Final receiver / strict preparation | Receiver could be adopted and returned to its old owner | Owner, node and complete receipt must still match. Full Tree.version plus document serial detects same-owner changes and roundtrip adoption. Strict host preparation stamps only the successful complete result and revalidates a genuine root. |

`ProjectionReceipt` captures native owner ID, unique document-state serial, full
Tree.version (including collection invalidation), CSSOM/live-state revisions and
private volatile revision. Its equality is only for one synchronous attempt.
The owner-aware loop restarts the original already-converted selector, discarding
all partial replacements. Eight unsuccessful attempts throw the existing
`RangeError: Selector owner rewrite budget exceeded`; no hidden ninth attempt or
extra argument conversion is allowed. Disarming the mutator restores fresh-query
operation. Microtasks remain under the existing explicit policy, with no new
checkpoint; queued custom-element work is delivered only at existing boundaries.

Thrown classifier exceptions and termination stop without retry. The non-strict
interest hook has an existing report-and-continue contract: a stable failed hook
still gives the historical two reports/null result. If reporting invalidates the
attempt, a strong per-attempt V8 root preserves and throws the exact already
reported value once instead of replaying it until exhaustion. A newer reporting
exception or termination takes priority. This is an explicitly chosen abnormal
host-hook contract, not Chrome behavior inferred from private hooks. See
[reported-error evidence](selector-reported-error-order.md).

## Reachability and independent controls

The preserved `pseudo_reaction_stable_probe.js` uses actual public DOM APIs and
an independent same-origin child realm. Its source-hashed Chrome 158 control
covers synchronous custom-element callbacks making nested selector queries,
MutationObserver delivery after the synchronous query, same-realm and child-realm
adoption during argument conversion, original thrown-sentinel identity after
adoption, invalid receiver before conversion, and same-owner checked-state
mutation during conversion. These are the reachable public cases; the engine
compares the full result leaf by leaf in
`pseudo_reaction_matches_chrome158_independent_context`.

On 2026-11-30, the official [Chrome for Testing Stable metadata](https://googlechromelabs.github.io/chrome-for-testing/last-known-good-versions.json)
returned timestamp `2026-11-30T13:15:01.032Z`, Stable `158.0.8127.88`, revision
`1727472`. This independent recheck matches the preserved actual recording's
version and executable identity. No new browser recording was made by this audit,
and no older control is relabeled. The preserved receipt identifies mac-arm64,
Chrome `158.0.8127.88`, V8 `15.8.62.31`, executable SHA-256
`61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`,
probe SHA-256 `12aecb28903a9562bc8b461e07fa043147704cd3b25a5276c7e03588b78f44a8`
and collector SHA-256 `305b98b1afacc66d71e9ce070c9b550000cb44acdc68f962efb2a67d8e196626`.

The pending-reaction tests inject a native mutation that public mutators normally
flush before returning. They demonstrate restart after checked-state changes,
new candidates, sibling reorder, descendant/receiver adoption, and changes to an
earlier popover rewrite. They do **not** establish public Chrome query-time
reachability of that pending state. Likewise, stationary-receiver exhaustion,
repeated/roundtrip adoption through the test hook, malformed returned arrays,
private classifier replacement, forced GC during reporting, and termination are
host/native robustness controls. Chrome has no corresponding private injection
API; the eight-attempt RangeError is an engine safety policy, not a claimed Chrome
retry behavior. The combined focus/removal controls also inject pending work and
remain scoped robustness evidence rather than universal focus/selector parity.

## Gates and integration qualification

The final source-manifest receipt is
`/private/tmp/v088-removeall-boundary-final-coverage/FINAL-RECEIPT.json`.
It records 1,279 passed, zero failed, six existing ignores and macOS ARM64 LLVM
coverage 26,599/27,253 = 97.60026419109823%, above the unchanged 97.6% floor.
The margin is very small. The receipt's identity HEAD names parent `8f03f579`,
while its SOURCE.json includes the final test additions committed as `52ab5385`;
use source-manifest identity, not the parent label, when matching this evidence.
This is not Linux/platform-matrix acceptance. Older 1,245-test and reported-error
focused normal/snapshot receipts retain their exact historical source scope.
No test pass, full new normal/snapshot rerun, performance result or additional
platform coverage is claimed for this documentation-only audit.

Release integration must include the stronger follow-up graph, preserve its
exception/termination controls and all focus changes, then run combined normal
and snapshot gates on the actual merged source. A separate focus lifecycle audit
can require additional fixes without changing the selector reachability claims.
