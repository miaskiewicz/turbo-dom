# Generated-worker watchdog cancellation evidence

The cause of the three original archived battery timeouts remains **unknown**. These checks are separate diagnostics. No result in the frozen 401-variant archive is replaced.

## Observed delay

The pinned WPT `resources/testharness.js` creates its watchdog during initialization and resets it during the adapter's initial `setup`. Its completion path leaves that watchdog scheduled. A Node worker can therefore emit a completed report, then remain alive until the timer expires. The adapter now owns timers created only during those two synchronous host calls, for the exact reviewed harness SHA-256. It cancels those timers at WPT completion or when execution throws. Fixture timers remain scheduled. An incomplete normal return keeps the watchdog referenced.

The retained comparison runs the same generated XML fixture, exact resource map, and original 15,000 ms outer budget serially against the old worker from `0645134c29a26e3dd19a9098890811ed5c71aa61` and the final candidate. The old worker produced stdout at 124 ms and exited at 10,115 ms. The candidate produced stdout at 178 ms and exited at 183 ms. Their stdout bytes match exactly; both exit zero and report harness completion status zero. Both retain two passing subtests and the same one failing subtest. This is a timing comparison, not a claim that the fixture passes or that the adapted host is browser-faithful. This proves the watchdog tail in this diagnostic. It does not establish a cause for any historical timeout.

The WPT checkout is revision `e4262470e942d456c363f674c6b5eec749845aca`. Its testharness SHA-256 is `7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa`. The comparison retained before/after hashes of the reused native addon, which match. No build ran. These hashes do not prove source-to-binary identity or full dependency provenance.

## Checks

The focused run passed 27 tests with no skips. It checks prompt CLI exit, real async AbortSignal timers, a genuine pending harness timeout, errors in fixture callbacks after completion, a fixture initialization error, and a late fixture callback after that error. Unit tests cover same-delay guest timers, native callback arguments and receiver, referenced pending deadlines, nested capture, explicit cancellation, unknown harnesses, and patched Set methods.

The worker runner regression suite passed 12 tests. The code committed as `a01b9e010ef6060b68f9a71cf9d6d6b72a23ba38` passed its normal commit hook: 1,886 tests passed, zero failed, one skipped and two existing TODOs; coverage was 100% lines/functions and 97.33% branches. The final normal commit hook log is retained as `commit-hook.log`. The earlier post-restart hook first failed only because npm's default cache was not writable in the sandbox; the unchanged gate then passed using a writable npm cache. That run passed 1,886 tests with zero failures, one skip and two existing TODOs; coverage was 100% lines/functions and 97.32% branches. No hook or coverage floor was bypassed.

The existing deep-PI child test passed with its unchanged 30,000 ms budget: 7.19 seconds alone, 7.86 seconds in the first full suite, and 11.57 seconds in the next full suite. These samples do not reproduce or explain its earlier reported timeout. The final commit hook repeated the deep-PI check successfully at 7.60 seconds. No timeout budget was increased.

## Scope and retained records

Only synchronous timers created by the pinned harness during host initialization/setup are owned. Fixture-created timers, including timers created by later fixture calls to `setup`, are outside this ownership scope. Existing special async CLI exit behavior is unchanged.

The exact diagnostic script uses machine-local paths and `HEAD` as the baseline at execution time; that baseline was `0645134c29a26e3dd19a9098890811ed5c71aa61`. It is execution evidence, not a new DOM oracle. The source patch records the candidate bytes. Raw JSON and logs are copied without edits. The archive verifier checks retained hashes and diagnostic assertions; it launches no workers or browsers.

Run `python3 verify-evidence.py` from this folder to check hashes, committed source identity, identical reports, unchanged resource maps and the recorded gate results.
