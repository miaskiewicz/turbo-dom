# Browser-env test gate audit

The shared test helper previously allowed direct JavaScript exceptions to be
logged without failing the Rust test. A checked test-only helper and a scoped
bootstrap exception collector are in progress. Until their ordinary callers are
migrated and checked, a passing test count is not proof that all JavaScript
assertions ran. Synchronous checking alone does not catch later Promise
rejections; asynchronous callers need explicit completion or error checks.
Production bootstrap and intentional termination behavior are separate.

On the clean baseline used for the helper audit (`e84abf6a`), the following
eight existing Rust assertion failures were reproduced individually. They
remain release-gate work; none should be hidden by weakening the tests.

| Test | Baseline symptom | Status |
| --- | --- | --- |
| `every_member_avoids_page_patched_builtins` | SMIL frame queue reached page-patched Promise species. | Focused fix merged as `b7405ce9`; final suite rerun needed. |
| `focused_removal_event_order_matches_chrome_after_snapshot_rehydration_587` | adoptNode error message used lifecycle rather than blur wording. | Focused fix merged as `afda6b97`; final suite rerun needed. |
| `focused_removal_event_order_matches_reviewed_chrome_587` | Same adoptNode error-message mismatch. | Same focused fix; final suite rerun needed. |
| `computed_cascade_namespace_reads_stay_bounded` | 208 namespace reads, budget 176. | Under investigation; no test relaxation. |
| `flush_builds_no_records_when_nothing_observes` | 200 records, expected 0. | Open; eager SMIL observer is implicated, but removing it without dynamic SVG lifecycle proof is unsafe. |
| `unrelated_retained_document_counter_proves_empty_read_fanout` | 3378 foreign-empty visits, expected 0. | Open; ownership/observer path under investigation. |
| `pending_native_job_retains_retired_frame_document_then_releases_it` | 2 retained, expected 1. | Open; native-job/frame lifecycle under investigation. |
| `iframe_second_realm_bridges_post_message_both_ways` | Missing value was unwrapped. | Open; iframe/message bridge under investigation. |

Separately, the checked helper newly exposed an `Error: infinity` in
`chrome158_surface_tests::counter_calculated_integers_match_chrome158`. The
counter implementation needs a product fix and a real throw-based regression.
All final gates need a fresh run against the same source-identified build; the
baseline observations and individual fixes do not establish that release is
ready.
