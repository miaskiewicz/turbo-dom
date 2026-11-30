# Selector projection: already-reported private hook failures (#588)

This is an abnormal host-injected failure contract. No public Chrome query-time
reachability or parity claim is made.

## Executed causal comparison

The same failing private interest-classifier hook and stationary-owner `onerror`
handler were tested on original `f03ee8c2c5a6b1a0a22b08bbbd41bb23e8dd305c`
and pre-fix `52db4ec4`. The handler optionally changes a body attribute. Selector
argument conversion runs exactly once in every case.

| Source | Handler does not mutate | Handler mutates |
| --- | --- | --- |
| f03ee8c2 | 2 hook failures/reports, null | 2 hook failures/reports, null |
| 52db4ec4 | 2 hook failures/reports, null | 8 hook failures/reports, retry-budget RangeError |

Original raw log: `/private/tmp/selector-588-reported-failure/.evidence/reported-error-order/ORIGINAL.log`,
SHA-256 `db9efa7ccf8f7b41e6f7118db71ab81a2e63a486dd8793f1cb7ed84151ab69a3`.
Pre-fix current raw log: `/private/tmp/selector-588-reported-failure/.evidence/reported-error-order/CURRENT.log`,
SHA-256 `26e5c245d0bc952935bfacd0877efe86ea1e178472658a99fcfa8db2859d8c22`.
The local receipt preserves these comparisons and explicitly excludes cached-binary
and termination-setup diagnostic attempts.

## Intentional failure policy

A genuine private hook exception is still reported through the existing window
error channel. A per-attempt strong V8 root retains that exact exception while
reporting can run guest code and GC. If the attempt's receipt then became invalid,
the query propagates the original exception value rather than replaying an already
reported failure, matching stale transformed paths, returning undefined, or
inventing a retry-budget error. This deliberately changes the abnormal invalidating
failure outcome from both historical behaviors.

A stable receipt preserves the existing non-strict two-report/null path. Strict
hook exceptions, new exceptions from reporting, and execution termination retain
priority over the retained reported error. The retained value lasts only for this
attempt; it is not a failed-answer cache or cross-query memo.

## Focused controls

`interest_reported_error_tests.rs` checks original error identity, TypeError class,
message, one report and one selector conversion across querySelector,
querySelectorAll, matches, closest, and webkitMatchesSelector. It also covers
cross-document adoption plus actual V8 low-memory collection during reporting and
successful queries afterward; stable two-report/null behavior; a newer reporting
exception; strict exception identity; and termination in both classification and
reporting. The suite uses the normal and startup-snapshot installs with one Cargo
job and one test thread. Full combined-release gates remain the integration owner's
responsibility.

Final focused results: 6/6 new regressions pass in normal and snapshot startup.
The containing interest suite passes 9/9 in each mode (the six are included,
not additional unique tests). Strict browser-env all-target Clippy with
`host-internals,test-support` and workspace formatting checks pass. All runs use
the pinned macOS V8 158 archive/bindings; no V8 SDK build or full suite was run.

Raw causal logs, rejected diagnostic attempts, final logs, witness sources and the
final receipt are preserved locally under
`/private/tmp/selector-588-reported-failure/.evidence/reported-error-order/`.
