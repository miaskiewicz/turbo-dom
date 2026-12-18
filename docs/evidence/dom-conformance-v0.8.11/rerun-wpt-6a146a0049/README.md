# Frozen 401 WPT run: 6a146a0049

These local runs use clean source `6a146a0049feda29de95edc28354e6c486bb53b6`, tree `add171235e2c1fdb6103097104567b3cb1a2fea4`, and WPT `e4262470e942d456c363f674c6b5eec749845aca`. The exact frozen 401-variant selection remains SHA-256 `2a3bf3127e6f7b9f613343575af7e1a3c84dcf49a84ec6f905dbd7c4712722c3`. The fresh preflight plan is `24ad3891dc6f063163fa82450e2fa6cee2aac5fd8b5af877655fe52b7e276bda`. All routes were ready; readiness does not certify host fidelity.

## Raw results

Each valid engine completed all 401 variants, with no unsupported, incomplete, timed-out, or harness-error variants. Each report contains 47,048 subtests. Journals contain one header, 401 indexed records and one final totals record; every record and totals object matches its report.

| Engine | Raw pass | Raw fail |
| --- | ---: | ---: |
| npm | 46,401 | 647 |
| Rust browser-env | 46,729 | 319 |
| Chrome 158.0.8127.88 | 46,729 | 319 |

Raw totals include adapted hosts. They are not confirmed DOM conformance totals. Rust native-core checks are a separate API surface and were not executed as WPT here. The copied native-core probe was built, but this archive does not add its checks to the WPT denominator.

The reports retain their separate ordinary, virtual-clock, Window-host, classic-host and load-host buckets. npm's ordinary runner bucket is 2,206 pass / 518 fail. Rust's is 1,849 pass / 57 fail. The planner and runtime apply distinct adaptation labels; do not combine their buckets as though they were the same classification.

## Raw alignment and qualified comparison

A fully aligned raw variant means identical subtest names and status values against Chrome. Rust aligns on 401 variants: 306 with no known adaptation and 95 provisional by the preflight plan. npm aligns on 306: 193 with no known adaptation and 113 provisional. npm differs on 400 subtests across 95 variants: 364 fail against a passing Chrome row, and 36 pass where Chrome fails. Matching failure statuses alone do not prove equal observable behavior.

Both comparators retain 386 compared variants and 15 uncomparable variants. The 15 contain Chrome failures and remain outside confirmed comparisons, including registered deviations that could not be classified. Among compared variants, Rust has 386 raw fully aligned variants (296 plan no-known-adaptation, 90 provisional); npm has 299 (189 and 110). All comparator rows have the ordinary `pass` label in 295 Rust variants and 189 npm variants. One Rust variant labeled no-known-adaptation by the planner retains staged-frame provisional labels at runtime. No-known-adaptation is not a trusted-host label.

The Rust comparator has 1,691 ordinary passes and zero ordinary failures. npm has 1,288 ordinary passes and 207 ordinary failures. All provisional and heuristic rows remain separately labeled in the full comparison artifacts. npm's 647 raw failures break down as 207 ordinary comparator failures, 32 Window-host, 25 classic-host, 49 virtual-clock, three load-host, one realm-identity heuristic, and 330 in uncomparable variants. Rust's 319 failures are all in the 15 uncomparable variants. All 319 also fail Chrome; this is raw status alignment, not an explanation of their behavior. Of npm's 647 failures, 283 also fail Chrome and 364 fail against passing Chrome.

Two registered direct behavior controls matched the report's copied document probe. Neither produced a registered WPT classification. The PI case now emits a Chrome-style `Failed to execute 'createProcessingInstruction'…` error, while the pinned old candidate message is `Invalid processing instruction`; the exact message matcher rejects the changed signature. Its resource set and Chrome message still match. The standalone EventTarget signature matches, but the fixture uses a provisional classic host, which intentionally prevents deviation classification. This is not a source mismatch. The direct-control source-to-binary claim remains caller-supplied.

## Compared with the prior frozen run

The [9a5 archive](../rerun-wpt-9a5b1cb47/README.md) remains unchanged, including its original three timeouts. Both runs use the same frozen source/variant set and identical resource maps. Among variants complete in both runs, no subtest names were removed or added. npm changed 156 failures to passes, with no pass-to-fail transitions. Its old timeout now contributes 48 passes and one failure. Rust's old timeout contributes two passes; Chrome's contributes five. Source commits and host revisions differ, so this is not isolated causal attribution.

| Engine | Prior raw pass / fail | Current raw pass / fail |
| --- | ---: | ---: |
| npm | 46,197 / 802 | 46,401 / 647 |
| Rust browser-env | 46,727 / 319 | 46,729 / 319 |
| Chrome | 46,724 / 319 | 46,729 / 319 |

The old npm timeout fixture completed in 91 ms; Rust's in 385 ms. The old Chrome timeout fixture completed in 788 ms. Every current worker has a bounded trace; none is truncated, and no cleanup error was reported. Rust's slowest Range fixture completed in 31,859 ms under its existing reviewed budget. Budgets were not raised. No historical timeout cause is proven. The separate [watchdog evidence](../generated-watchdog-a01b9e010/README.md) proves a generated-worker watchdog tail in its own diagnostic; it does not explain the old three timeouts.

## Build and environment

One exclusive shared Cargo target built the four browser-env probes, native-core probe and npm parser/CSS addons from the frozen source. Runs used read-only copied probes. Full commands, build logs, source and binary hashes, SDK archive/binding hashes, generated V8/tiny-skia trees, Cargo metadata and 255 external Cargo source trees are retained. The generated index.js and index.d.ts were restored byte-for-byte, and the release checkout stayed clean. The pinned Chrome executable SHA-256 is `61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`.

npm ran first, then Rust, then Chrome, with one battery runner active at a time. The first sandboxed Chrome attempt could not bind its loopback server: all 401 rows were `listen EPERM` harness errors, with zero subtests and no child-start traces. It is retained unchanged under `blocked-chrome-environment/`, excluded from valid Chrome results. After that runner ended, a separate Chrome run with escalated sandbox permissions completed the 401 cases. The initial orchestration script also stopped before any runner launch due to macOS Bash's empty-array `nounset` behavior; the failed line remains in `logs/engines.log`.

The build reused incremental Cargo intermediates. Hashes identify local inputs but do not independently establish upstream provenance or a reproducible build. Platform SDK/support libraries, toolchain support files, all transitive npm inputs and the full environment were not completely hashed. Binary copies remain machine-local at the paths in the claim; they are not checked in. The runner correctly retains its caller-supplied source claim limits. This archive does not certify hosts or full DOM conformance. No remote CI ran.

## Verify retained bytes

`hashes.json` records each copied source path, archived SHA-256, uncompressed SHA-256 and byte count. Reports, journals, comparisons and preflight are gzip-compressed without changing their raw bytes. Run `python3 verify-evidence.py` in this folder for read-only archive checks. Retained scripts document exact machine-local run commands; they are evidence, not portable commands to launch new batteries.
