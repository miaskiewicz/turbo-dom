# Exact Observable sources in the public npm realm

This host runs the 14 reviewed generated Observable Window variants in an isolated Node child, using the same JavaScript realm as the public npm runtime. It retains Node's genuine Error, TypeError and RangeError constructors. It does not alias them into a VM. The runtime Window remains distinct from Node's global object; every row remains provisional.

The initial lane base was `0fca92545`. Final host source `053515078` is rebased onto release `e045032c7`, preserving strict Chrome delivery checks. That release source does not install Observable. Its missing provider fails closed. Positive execution here uses a separate `git archive` of runtime commit `fb220a6bfd45c3db717e9a5ceefff4d7f19f7981`, with the exact **uncommitted, held author overlay v2** described in `author-overlay-v2-manifest.json`. This is diagnostic evidence, not release execution, approval of that overlay, or approval of the Observable feature. Promise species and standalone EventTarget constructor/prototype concerns remain outside this host fix.

The proof verifies all 66 runtime source files against the named git archive or the retained overlay manifest before executing. It records those hashes, the integration's harness module hashes, Node executable/version/V8 identity and existing artifact hashes. These identify local inputs. They do not prove source-to-binary reproducibility, all transitive dependency provenance or absence of unreported adaptations. No native build ran.

| Scoped result | Count |
| --- | ---: |
| Exact Window variants | 14 |
| Named WPT subtests | 86 |
| Raw passes / failures on author overlay | 86 / 0 |
| Raw status matches with prior Chrome report | 86 |
| Focused host/consumer regression tests | 211 passed, zero skipped |
| Existing event same-realm tests | 4 passed, zero skipped |

The prior Chrome report uses version 158.0.8127.88 and the same original resource hashes. It is retained here as a raw named-status reference. This task does not add fresh Chrome delivery evidence or classify these rows as confirmed DOM conformance. The full frozen 401 battery was not run.

## Exact admission and evidence

`npm-observable-same-realm.mjs` lists each original source SHA-256, expected subtest count and exact sorted-name digest. Each route accepts only its generated Window URL. Worker, query and fragment variants remain outside this admission. The worker snapshots precisely the source, testharness and reporter bytes; changed bytes remain unsupported even if the caller refreshes its expected hash map.

The same `npm-event-same-realm-worker.mjs` serves the existing event cases. Observable admission adds strict evidence for real Node tasks, suppressed output, genuine error reporting and exact executed source. It uses actual runtime constructors and methods. It installs no substitute Observable, callback body, error constructor or `instanceof` implementation.

Twelve source scripts execute byte-for-byte. The existing reviewed map and passive callback guards remain: they wrap otherwise swallowed assertions with the real WPT `t.step_func` and check callback counts. These strengthen the source assertions. Their transformed source hashes are pinned separately from original resource hashes and checked before execution. Original resource maps never pretend to identify the transformed bytes. The reporter resource is pinned but not executed; output is explicitly suppressed and this limitation is required in the provisional evidence.

The worker checks engine-generated intrinsic exceptions independently of global constructor names. A foreign TypeError and a foreign RangeError must each fail the genuine WPT assertion. A deliberately failing assertion, direct event listener and Observable listener must also produce their exact expected failures. These internal rows are removed; the 86-row WPT denominator contains none of them. Missing or extra source rows fail the exact inventory.

The task sentinel observes a native microtask before a real timer and confirms cancellation. It does not model browser scheduling generally. The old virtual-clock Observable worker remains available for diagnostic tests but is no longer the npm route for these 14 sources. Comparators, failure attribution and coverage reject its historical evidence for these routes.

## Genuine errors must remain observable

Before loading WPT, the worker deliberately generates three known errors: an observer callback throw, an unhandled source error and an error after closure. It requires the original error identities, genuine trusted cancelable ErrorEvents and the correct runtime Window target. It cancels only those three known proof errors, then removes its handler before any WPT source runs. A no-op reporter is rejected before fixture execution.

Negative controls confirm that corrupt ErrorEvent payloads fail admission while uncanceled errors remain visible on stderr. A separate deliberately unhandled callback fault during source execution reaches a nonzero WPT harness status; it is not suppressed or relabeled as a pass. These are explicit test mutations, not edits to the retained WPT files.

Other controls drop the foreign-error and listener sentinel rows, weaken the assertion function, lose Observable delivery, replace timers with synchronous calls, alias each intrinsic error constructor, alter every original resource, omit/add rows and inject real map/passive callback faults. Host faults fail closed. Genuine product assertion failures remain present as failures with provisional host evidence.

## Reproduction and remaining work

`validation.json` contains exact machine-local commands. The focused tests require an explicit integration root and verify its six changed harness modules byte-for-byte against this branch before spawning it. Reconstruct the integration from the named git archive and retained author patch; copy this branch's six host modules listed in the test. The original reporter-less integration is a separate negative control. The script retains machine-local artifact paths; it is an evidence recipe, not a portable build or unattended battery command.

A final clean release merge still needs the actual Observable runtime fixes, fresh exact-source host controls, the full frozen selection and pinned Chrome delivery evidence. The supplied author overlay remains held. No remote CI, push, PR or publish occurred.

The initial normal source-commit hook exited zero with 1,962 tests (1,959 passed, zero ordinary failures, one skip and two existing TODO cases). Lines/functions were 100%; branches printed 97.29%, below the required exact 97.3%. The log is retained. Hook acceptance does not clear that exact floor; the initial result remained held. The merged genuine conversion/GC and DOMRectList controls were retained, then the final normal hook passed on current release. No gate was lowered.

## Final source and exact gate

`validation.json` compares all six executed host modules byte-for-byte with source commit `053515078`, the frozen integration and the final proof's harness hashes. The focused suite is 211 passed, zero skipped. Explicit synthetic Chrome delivery inputs are used only in comparator unit tests, never in the execution proof or prior Chrome reference.

The final normal hook ran 1,995 tests: 1,992 passed, zero ordinary failures, one existing skip and two existing TODO cases. Measured JS runtime coverage is 23,722/23,722 lines, 3,946/3,946 functions and 16,384/16,828 branches (97.36154028999287%). The exact integer comparison is `16,384 * 1000 >= 16,828 * 973`. This clears 97.3% without rounding or threshold changes. This gate measures the committed branch runtime; the held Observable overlay's separate 86-case proof is not folded into these coverage figures.

`exact-coverage.json` uses the installed Node coverage merger with the normal include/exclude options on the 373 retained normal-hook profiles. `runtime-v8-coverage.json.gz` retains the merged raw runtime ranges. `coverage-replay.json` independently replays those retained ranges through the same merger and matches every integer total. The first under-floor log remains historical evidence only. `final-normal-hook.log.gz` is the current passing log.

The worker also waits one Node event-loop turn after WPT completion. A genuine unhandled Promise rejection is logged to stderr, retained in `asyncErrors` and reported as a harness error before process exit. This prevents an immediate exit from hiding a late rejection. It does not drain arbitrary future timers; the exact reviewed sources and unchanged bounds define this host's scope.
