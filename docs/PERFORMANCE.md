# Performance measurements

Parsing, npm computed style, native V8 DOM and native layout/painting exercise
different paths. Results below identify the workload and comparison. Do not add
percentage gains from different studies or treat microbenchmarks as application
speed guarantees.

## 0.8.10 work reductions

The latest source-bound [work-count receipt](evidence/v0.8.10-perf-work-reduction.json)
covers runtime `62e5ae81`: default key-order merge allocations fall from 87 to
zero, and native namespace reads fall from 208 to 176 for 16 controlled style
rebuilds. Overlay values are borrowed through a held owner instead of deep-copied.
These are scoped work reductions, not an application speedup guarantee. The
CSS-only paired production micro was near flat: median style time -0.31%,
installation +1.31%. Do not attribute a whole turbo-test version delta to it.

A [fresh stock warm UI block](https://github.com/miaskiewicz/turbo-test/blob/37a9170/docs/evidence/perf-0810-study/stock-ui-warm-62e5.md)
compares published 0.8.9 with ordinary 0.8.10 on DOM `62e5ae81`. All eight
measured 7,551-test runs pass. Median wall favors 0.8.10 by 1.12%, while mean
wall is 2.74% higher and adjacent pairs split two faster/two slower. External
activity remains a caveat. This is near neutral, not a firm 1% win, and does not
reproduce the earlier `811f2d01` warm-UI slowdown in that one block. Experimental
runner trials remain separate from this stock comparison.

## Earlier application and fixture studies

| Study | Comparison and workload | Wall time | Child CPU |
|---|---|---:|---:|
| Native diagnostic interceptor | Same frozen turbo-test/V8 158 graph, interceptor off vs on; full 7,526-test UI suite, three ABBABAAB blocks | -4.26% | -3.50% |
| npm Rust CSS migration | Published 0.8.7 JS CSS vs private versioned 0.8.8 Rust CSS; actual Vitest fixture, 29 tests, three ABBABAAB blocks | +12.09% | +15.97% |
| Bulk descriptor experiment | Same private 0.8.8 Rust CSS, bulk vs existing snapshots; same fixture, three ABBABAAB blocks | -0.26% | -0.45% |
| Native-owned result experiment | Same private 0.8.8 Rust CSS, native-state vs wire results; same fixture, three ABBABAAB blocks | -0.26% | -0.64% |

Negative means less time/CPU. Every retained measured run passed its exact test
inventory. Each three-block study has 24 measured runs. The two latest npm trials
had mixed block/pair directions and effectively flat totals; neither establishes
a repeatable speed win, so no snapshot implementation or result default changed.
JavaScript remains the npm CSS default. Rust CSS remains explicit opt-in.

The native interceptor study used the user-approved frozen turbo-test `35b102f`
and DOM `478ea72d` graph with one same-binary toggle. It does not claim latest
combined release performance. The shipped source change is `dfce660f`; normal and
snapshot gates each passed 1,051 tests with six existing ignores, logging controls
passed 32/32 in each mode, and strict checks passed. A clock-discontinuous partial
block was discarded in full and replayed; complete earlier blocks were retained
without selecting on outcome. See the [native receipt](../tools/parity/evidence/core-interceptor-2026-12-02.md).

The npm migration comparison used actual packed artifacts, native parser in both
arms, Node 26.11.0, Vitest 4.1.11, one worker and no Vitest cache. Runtime, parser,
artifact and compiler provenance differ across releases, so it is not a pure
CSS-engine attribution. It misses the proposed within-5% migration target.
The private 0.8.8 package is a versioned preparation artifact, not a publication.
[Summary and measured results](benchmarks/css-npm-2026-12-02.json).

## Where npm Rust CSS spends work

A diagnostic worker CPU profile highlighted request validation/snapshotting,
matching/context preparation and `getComputedStyle`. An untimed boundary audit
counted 298 calls: 118 matching resolutions, 118 CSSOM serializations, 14 matching
installs and setup/metadata calls. It counted 511,362 input and 615,126 output
JavaScript string units. These are logical UTF-16 units, not physical copy bytes.

Native-owned result mode reduced that audit to 180 calls, 433,705 input and
463,972 output units, eliminating the 118 separate serialization callbacks. The
full fixture stayed flat: fewer transfers alone did not establish lower suite
CPU. The bulk descriptor microbench used about 15% more CPU; native-owned result
micro CPU rose 4.68%. These micro results and the mixed full-fixture results are
kept together, rather than selecting whichever appears favorable.

Profiles charge some Rust/native work to JS boundary frames and were diagnostic,
not paired performance tests. Inclusive stacks overlap and cannot be summed.
No claim of isolated Rust CPU attribution is made.

## Earlier work and reproducibility

[Historical README measurements](benchmarks/README-HISTORY.md) preserve earlier
parser, CSS, layout, font and image benchmarks and their original qualifications.
The [CSS prefix-reuse](benchmarks/css-style-prefix-reuse-2026-11-29.json),
[key-encoding](benchmarks/css-key-encoding-2026-11-30.json) and
[retained-repaint](../tools/parity/evidence/retained-repaint-585.json) receipts
keep their original work controls. Historical Chrome 156 fixtures retain their
identity; they are not relabeled Chrome 158 acceptance.

For paired native layout refs use [the cascade runbook](CASCADE-PERFORMANCE.md).
Before timing, freeze source, artifacts, parser/backend options, test inventories,
cache state, worker count and compiler/SDK identity. Alternate order, report all
complete prespecified blocks, reject whole interrupted blocks and record host
load/clock discontinuities. The latest npm trials verified the dependency closure
before and after each study and found no guard conflicts; ordinary desktop
activity remains possible. These are local workload results, not universal claims.
