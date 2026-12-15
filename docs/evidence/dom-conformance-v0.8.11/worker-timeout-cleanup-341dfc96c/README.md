# Worker timeout cleanup evidence

The cause of the three original battery timeouts is still **unknown**. These are separate diagnostics. They do not replace any outcome in the [frozen 401 archive](../rerun-wpt-9a5b1cb47/README.md).

The coordinator reported that the three original batteries ran in parallel. Those runs did not retain per-worker timing, CPU, process-tree or partial-output data. Their records do not prove resource contention, a budget defect, suspension, or a cleanup fault as the cause. The new cleanup tests prove a harness fault under a constructed timeout. They do not link that fault to the three old timeouts.

## Exact worker retries

[exact-three-diagnostics.json](exact-three-diagnostics.json) retains the full worker reports and traces. Each retry used the same resource-hash map as its archived timeout. Each kept the original 15,000 ms outer budget. These were three worker runs, not a new 401-variant battery.

| Engine | Fixture | Elapsed | Subtests |
| --- | --- | ---: | --- |
| npm | `dom/nodes/Document-createProcessingInstruction-xhtml.xhtml` | 104 ms | 48 pass, 1 fail; provisional Window host |
| browser-env | `dom/nodes/Element-removeAttribute.html` | 399 ms | 2 pass |
| Chrome | `dom/nodes/name-validation.html` | 893 ms | 5 pass |

All three workers exited zero and reported harness completion status zero. A completed retry does not explain an earlier timeout. Adapted npm and browser-env outcomes do not certify host fidelity.

## Real Playwright cleanup check

[real-playwright-cleanup.json](real-playwright-cleanup.json) records one synthetic timeout using the existing Chrome 158 binary and Playwright `chromium.launchServer`. It used a 4,000 ms test deadline. The run kept `ETIMEDOUT`, finished at 4,033 ms, and exited the worker through its SIGTERM exit hook with status 143. The timeout did not become a passing result.

A read-only OS process snapshot found five members of the test browser's process group before cleanup and zero after it. No snapshot or cleanup errors were recorded. This checks one cooperative Playwright path and the observed process group. It does not prove cleanup for every Chrome launch path or for processes outside that group.

The archived [diagnostic script](diagnostic-script.mjs.txt) is the exact script that ran. Its paths are machine-local. It is retained as run evidence, not as a portable command or a new DOM oracle.

## Scope and limits

The fix committed as `341dfc96c274a6bf2f37ada38c42700117e5772f` keeps fixture budgets unchanged. It adds owned POSIX process-group cleanup, bounded SIGTERM/SIGKILL and pipe-close waits, parent signal/exit cleanup, and bounded traces and failed-worker output. Trace PIDs never authorize a process kill.

A worker stuck in JavaScript can miss its SIGTERM exit hooks. It can still leave a detached child. Windows cleanup targets only the worker. The regression suite checks and reports these limits; it does not claim blanket process-tree cleanup.

[synthetic-cleanup-comparison.json](synthetic-cleanup-comparison.json) is an earlier prototype check. At the same 500 ms deadline, the old direct-worker `spawnSync` kill left a nested probe alive, while the initial process-group prototype stopped it. This predates the final SIGTERM, parent-cancellation and pipe-wait hardening. It is evidence for the narrow cleanup defect, not a test of the exact final commit.

The real runs used a dirty feature candidate based on `834fbda0d`. Exact dirty file bytes were not hashed at execution. The final fix later added `finishedAt` and `wallElapsedMs` diagnostic fields. These records therefore do not establish execution of the exact final commit.

The runs reused existing frozen 9a5 parser/CSS addons and the document probe. No build ran for these diagnostics. [verification.json](verification.json) records archive-time binary hashes against the earlier [caller-supplied build provenance](../rerun-wpt-9a5b1cb47/build-provenance.json). The diagnostic script did not hash binaries before and after the runs. Those later hash checks do not prove runtime binary-to-source identity. Dependencies and toolchain inputs remain subject to the earlier archive's limits.

The reviewed final runner tests passed 10/10. The retained [normal commit hook log](commit-hook.log) shows 1,886 passing tests with zero failures, one skip and two existing TODOs. Runtime coverage was 100% lines, 100% functions and 97.33% branches. These gate results are separate from the archived diagnostic runs.

## Archive checks

[hashes.json](hashes.json) records byte counts and SHA-256 values for the raw run files, script and archive-time validation. The raw files were copied without edits. Run `python3 verify-evidence.py` from this folder to check their hashes, compare retry resource maps with the original archived timeout records, and check the recorded cleanup outcome. This reads retained files only. It launches no workers or browsers.
