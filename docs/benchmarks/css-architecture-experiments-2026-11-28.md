# CSS architecture experiments — 2026-11-28

Four independent candidates were compared with accepted commit `82b9a26f`
(production implementation `b2eed4ed`). Metadata streaming was selected first. The later complete-prefix style-reuse
candidate also passed its independent native and packed comparisons below and
is integrated. JavaScript remains the default CSS backend.

## Measurements

Each packed comparison used seven ABBA blocks, two warmup runs, and the same
29-test React/DOM fixture. Every run passed. Percentages below are matched median
deltas; negative values mean less time or CPU. The
[machine-readable receipt](css-architecture-experiments-2026-11-28.json) includes
every block, package/artifact hashes, fixture hashes, and structural counters.

| Independent candidate | Packed wall | Packed child CPU | Wall wins | Native replay CPU |
| --- | ---: | ---: | ---: | ---: |
| Stream compiled metadata | −0.59% | −0.87% | 6/7 | −11.81%, 7/7 wins |
| Fuse setup calls | −0.38% | −0.63% | 4/7 | +0.83%, 3/7 wins |
| Native structural selector evaluation | −0.16% | −0.37% | 4/7 | Not separately measured |
| Native request assembly | −1.05% | −1.44% | 5/7 | Not separately measured |

Assembly uses wire results in both arms. The other comparisons use native-state
results in both arms. These are independent comparisons, not a ranking of modes
or additive gains. A fresh comparison against JavaScript is separate work.

Owned compilers and tests were held during measurement. Initial process checks
showed no other Node/compiler workers, but Docker/VM background activity remained.
Per-run load and all outliers were retained. The native fused replay contains a
29.51% slower block; its mixed results do not establish a reliable improvement.
Host process checks were snapshots, not continuous monitoring.

A subsequent audit found candidate-only metadata `Map` bookkeeping in the fused
native replay harness. Its native delta therefore includes that harness work;
the packed comparison does not use this harness. A balanced replay is required
before attributing the native difference to the fused implementation.

The native replay recreates six captured models and resolves 118 captured requests
per iteration, with 100 iterations per measured run. It includes the N-API bridge
and Rust work, and excludes DOM capture and JavaScript request preparation.

## Follow-up on the accepted build

A fresh same-package comparison at `70ce7877` used the accepted native addon
`01f398e8…` in both arms, changing only CSS backend/result options. Across seven
ABBA blocks, Rust with `native-state-v1` results took **8.83% more wall time** and
**11.70% more child CPU** than JavaScript. Every run passed all 29 tests. The 2%
wall-time target remains unmet. The default Rust wire-result comparison is still
pending; JavaScript remains the overall CSS default.

These are matched block medians from a new run. Differences from older published
gaps do not isolate the effect of an individual change. The metadata improvement
above is its own direct Rust-before/Rust-after comparison.

The revised native matcher independently measured **+0.25% wall time** (3/7
faster blocks) and **−0.51% child CPU** (4/7 lower blocks). This is a mixed, roughly
flat result, not a demonstrated speedup; it remains unmerged. Its correctness
gates passed 140 native tests and all 144 checked matcher lines. It retains the
ordinary fresh-admission checks and reuses only immutable selector-program data.

The next matcher revision removes 3,248 duplicate descriptor reads and 32,081
units of duplicate snapshot encoding across the fixture's 14 matching calls.
All native request bytes and original JavaScript answers remain identical;
transported bytes remain 143,153. It passed 1,275 npm tests and the packed suite.
Typed request assembly passed 145 native tests, 655/655 checked lines and 1,270
npm tests.

On 29 November, full seven-block comparisons completed for those two revisions:

| Revision and comparator | Packed wall | Child CPU | Wall wins |
| --- | ---: | ---: | ---: |
| Matcher v1.2 versus v1.1, identical addon | +1.16% | +1.71% | 2/7 |
| Typed assembly v1.1 versus original native-state path | +0.71% | +0.41% | 3/7 |

Neither establishes a gain. Wall-time block deltas ranged from −3.76% to +5.82%
for matching and −5.51% to +8.68% for assembly. Browser, VM and system background
activity remained despite no flagged compute conflict during these complete
comparisons; the broad spread prevents attributing the small deltas confidently
to the implementations. Both remain unmerged. Isolated encoding/conversion and
captured-request replay are the next diagnostics. A subsequent external compute
worker interrupted fused setup; that partial run is not a timing result.

The successful comparisons used a 15-second sampled preflight and a process
check every three seconds. Owned build/test lanes were held, with ordinary
system background activity remaining. Earlier attempts interrupted by unrelated
CPU work were preserved and excluded based on load, never on the direction of a
candidate's result. This sampling does not establish continuous host isolation.

## Further revisions under validation

Captured-request replay found the same **68 parses/cascades and 50 cache hits**
in the original typed path and native assembly. Assembly was not losing cache
hits, but it cloned one request context for every reconstructed target. Revision
v1.2 moves the parsed context into the final target, reducing those clones from
206 to 138 across the fixture. All 118 outputs match. It passed 146 native tests,
650/650 checked lines, strict checks, and all 29 packed tests in both arms.
The removed copies contain 4,420 bytes of string/numeric payload, excluding
allocator and container overhead; this is not an allocation or speed measurement.

A separate matcher v1.3 uses an explicit flat query-row protocol. It preserves
all 2,548 ordered queries, including 2,117 empty rows, and the old object method
remains available unchanged. The actual packed capture shows:

| Matching transport | Object rows | Flat rows |
| --- | ---: | ---: |
| Full input bytes, including snapshots | 143,153 | 54,404 |
| Query-section bytes | 110,414 | 21,665 |
| Query descriptor reads | 11,845 | 9,297 |

Every answer matches both the original native method and JavaScript matcher.
Constructing flat rows adds 1,653 node-ID copies; it does not eliminate the
collector's empty arrays. The revision passed 143 native tests, 1,273 npm tests,
strict checks, and 29/29 packed tests in both arms. Native changed-line coverage
is now 169/169 after moving a named visitor to module scope; the initial
169/170 report is retained. This revision is independent of v1.2's
snapshot-prefix reuse.

A later public inverse makes this flat-copy revision **unpromotable** despite
those passing gates. A support callback can temporarily replace `Array.from`
and attach an extra own field to a returned candidate array. The original
encoder rejects it; copying only indexed values into a flat row drops the field
and incorrectly succeeds. The conservative v1.4 follow-up preserves the original
validation and method-getter order, then compacts only validated encoded output.
It passed 1,278 npm tests, 20 final focused controls, and all 29 packed tests in
each protocol. The native parser is unchanged from the covered v1.3 artifact.
The payload remains 54,404 bytes, but total descriptor visits rise from 20,945
to 36,094 because this version parses and re-encodes the validated data. It is a
correctness baseline, not a demonstrated optimization, and remains unmerged.
The earlier descriptor-saving claim does not carry over to this safer design.

Both revisions remain experimental and unmerged. An isolated encoder timing
attempt was invalidated when an unrelated compute worker appeared; it completed
no ABBA block and supplies no performance result. The smaller payload and fewer
context copies are verified work reductions, not evidence that the packed suite
is faster.

A separate exploratory encoder replay then completed seven ABBA blocks while
recording substantial competing compute load. Snapshot-prefix reuse reduced CPU
in every block: the matched median was −18.36% for the second encoding alone and
−15.50% for snapshot-plus-query encoding with the diagnostic N-API String
converter. The latter's per-corpus medians were 2.309 ms and 1.980 ms for 14
requests. The sink performs no CSS parse or cascade. These warm microbenchmarks
help localize the work, but do not establish a packed improvement or satisfy the
merge gate. Separate configurations were measured sequentially; their deltas
must not be added or interpreted as the cost of conversion alone.

A same-addon native-only replay subsequently completed seven ABBA blocks for
object versus flat matching input. The compact method used **18.39% less CPU**
(7/7 blocks), with median CPU per 14 requests falling from **0.466 ms to 0.382 ms**.
Exact outputs, owner setup and binary were identical. This excludes JavaScript
encoding and therefore does not establish a v1.4 end-to-end gain. A sampled
15-second preflight and three-second process checks found no flagged conflict;
ordinary VM, browser and system background activity remained. The following
packed comparison was interrupted before completion by VM load at 191.8% CPU;
its partial measurements are excluded.

## Validated: reuse complete computed prefixes

Source and captured-request analysis found that the 68 cache misses reconstruct
206 target styles. Forty misses request a complete ordered prefix already
computed by an earlier successful request; those prefixes account for 94 target
computations. The analysis reproduces the existing 50 exact cache hits and its
eight-entry eviction sequence, but does not simulate the byte cost of new proof
records. These are opportunities, not achieved savings or a performance result.

The isolated prototype will reuse only a complete prefix from one retained
Assembly result under the same immutable matching graph, exact context and all
limits. It must retain fresh validation and budget/default processing. Each view
must reject cached descendants outside its permitted targets and charge the
full reachable backing data under the existing eight-entry/64 KiB allowance.
No cross-owner reuse, relaxed invalidation, or production change is accepted.

The first executed prototype reproduces all 118 captured outputs. Core style
computations fall from **206 to 112**, with **94 reused computations** across 40
misses. All 206 route checks and 206 renderer-default computations still run;
50 exact cache hits and four cache removals are unchanged. The diagnostic's
baseline uses the original Full request protocol; a separate same-Assembly
comparison is required to isolate performance from request assembly.

Candidate result-cache payload peaks at 23,402 bytes (24,812 including retained
matching/graph data), within the unchanged cap. This is higher than the previous
assembly candidate's 16,613-byte peak because shared backing and proof receipts
are conservatively charged. It is logical retained-payload accounting, not a
heap-allocation measurement. The final prototype passes 157 native tests,
strict checks and 1,901/1,901 coverage lines, including the unchanged 575-line
parser-core gate. The initial 1,319/1,323 report is retained; fresh error controls
and helper decomposition close those gaps without exclusions. Full results and
already-admitted row iteration avoid the added membership scans; narrower views
still reject hidden descendants.

The optimized addon `2c5e3329…` passes packed 29/29 against assembly v1.2 with
identical runtime JavaScript and request/result protocols. A separate private
same-Assembly control confirms 206 versus 112 core computations, unchanged
routes/defaults and hits, and result-cache peaks of 17,911 versus 23,402 bytes.
That initial timing attempt was held before measurements by an unrelated Node
worker. The subsequent completed comparison is recorded below.

The single-pass compact encoder (v1.5) is also sealed. It preserves the original
source-reflection trace and default encoder, while constructing compact tokens
during the validated traversal. Measured descriptor reads fall from 36,094 in
v1.4 to 20,945; all 14 original/compact wires remain identical. Its full Node gate
passes 1,291 tests with 100% lines/functions, 97.36% branches and complexity ≤9.
Packed original/native/compact controls pass 29 tests per arm. The full original
wire is still constructed, so the extra token work must be measured; this
candidate also remains unmerged.

## Selected: streamed metadata

Borrowed serialization views replace the outer metadata JSON value tree. Raw
UTF-16 units, null fields, field order, selector policies, and scope metadata
remain identical. Nested selector/policy helpers remain unchanged. A private
one-time map-order check retains the original encoder for builds using
`serde_json` insertion ordering. No result cache or invalidation rule is added.

The allocation-only control compares the same six metadata outputs:

| Metric | Accepted implementation | Candidate |
| --- | ---: | ---: |
| Allocation calls | 67,398 | 23,560 |
| Cumulative requested bytes | 9,307,482 | 3,578,798 |

That is 65.04% fewer allocation calls and 61.55% fewer requested bytes. Requested
bytes include reallocations and do not measure retained or peak heap. The first
candidate call includes map-order initialization. Output bytes match exactly.

The final artifact is
`01f398e88a836b40064b3fc10eabb4e742a44bd245c77f3ec029d61f4031c945`.
It passed 137 native tests, five metadata insertion-order controls, strict checks,
301/301 checked native lines, and the unchanged 575/575 parser coverage gate.
An unrelated full insertion-order native-state golden failure was reproduced on
the untouched baseline; its expected wire was not rewritten.

## Candidates remaining experimental

**Fused setup:** an explicit protocol reduces setup crossings from 24 to 12 while
preserving 319,434 UTF-16 units of metadata and the `createFacts` ordering point.
The full npm gate passed 1,273 tests with 100% lines/functions and 97.33% branches.
Timing is inconsistent. A follow-up investigates unnecessary receipt finalizers
and allocations in the N-API property-definition helper.

**Native matching:** all 14 actual packed matching batches used the native
structural path. Every returned answer array matched the original JavaScript
matcher. The diagnostic covered 2,548 queries, 1,653 admitted candidates, and
214 converted nodes, transferring 143,153 additional input bytes. JavaScript
admission, budget accounting, and fallback remain; this first version does not
remove the full metadata round trip. It passed 135 native tests and the 1,267-test
npm gate at 100% lines/functions and 97.35% branches. Packed callbacks were 0.82%
slower. The next revision targets repeated program preparation.

**Request assembly:** Rust reconstructs inheritance targets from an owned graph
bound to the prepared model and freshly validated matching input. Full-scene
provider requests retain the original path. Across the packed fixture:

| Matching installation plus resolution | Accepted wire path | Assembly candidate |
| --- | ---: | ---: |
| Native calls | 132 | 132 |
| Transferred target objects | 352 | 0 |
| Transferred context objects | 352 | 118 |
| Total string argument UTF-16 units | 397,972 | 298,564 |

The roughly 25% transfer reduction includes the extra 6,285 graph units at
installation. Native targets still exist and use the original cascade. The
candidate passed 136 native tests, semantic controls, and packed 29/29 in both
arms. Its follow-up will validate assembly with native-owned style results before
selecting a combined protocol.

Raw evidence is retained locally under
`.evidence/css-perf-088/parity-program-19/`; packed ABBA records are under
`.evidence/css-perf-088/parity-program-07/current-opt-in/par19-*`.

## Completed style-reuse comparison

The sealed prefix candidate completed seven ABBA blocks against the same Assembly
v1.2 implementation without prefix reuse. Native replay CPU fell **10.38%**, with
all seven blocks improving. A separate allocation audit found **18.46% fewer
allocation calls** and **16.26% fewer cumulatively requested bytes**; it is not
a retained-heap measurement.

The full packed 29-test suite then completed seven ABBA blocks: matched median
wall time fell **0.99%** and child CPU fell **0.82%**, each with six winning blocks.
All tests passed every run. Sampled process checks found no flagged compute
conflict during this completed comparison; ordinary desktop/VM activity remains
a limitation. Interrupted attempts are preserved and excluded. These results
measure prefix reuse, not assembly versus the default path or JavaScript parity.
The validated change is integrated with accepted metadata serialization;
see the [raw receipts and artifact identities](css-style-prefix-reuse-2026-11-29.json).

The combined build passes 162 native tests and all 1,970 checked Rust lines,
including the 575-line parser core and accepted metadata module. Node coverage
passes 1,270 tests with 100% lines/functions and 97.32% branches. Fresh real npm
tarballs pass the shared 29 tests in accepted native-state, integrated native-state
and integrated assembly/native-state modes; separate native-method sentinels
confirm the selected path. These final integration runs are correctness checks,
not another performance comparison.

## Integrated package and encoder follow-up

Commit `97df8de9` combines accepted metadata streaming with native assembly and
complete-prefix reuse. Its first same-package JS comparison is invalidated:
post-run review found an unrelated `npm ci` at 184–368% CPU that the original
command-name guard failed to classify. Raw receipts remain preserved; no speed
claim is accepted from that comparison. The guard now recognizes package-manager
process names, and a fresh comparison is pending.

The separate v1.4/v1.5 compact-encoder comparison completed seven ABBA blocks
with identical native addon and fixtures. V1.5 measured **+0.49% wall time** and
**+0.60% child CPU**, winning three blocks each. Wall deltas span −6.79% to +8.54%;
this is mixed, roughly flat evidence, not a demonstrated packed improvement.
It remains unmerged. The subsequent same-package object/compact comparison was
interrupted by an unrelated type-generation worker and supplies no timing result.
The expanded post-run audit found no matching compute conflict during the
completed encoder comparison; ordinary desktop/VM activity remained. The JS
comparison is invalidated regardless of its reported delta. See the
[receipts](css-style-prefix-integrated-2026-11-29.json).

## Prospective complete-block retry

The integrated package completed a fresh comparison under a prospectively frozen
resumable protocol: warm both arms before each ABBA block, retain the first seven
valid complete blocks, and stop on any correctness failure. No earlier runs were
imported. All seven blocks completed in one window, with all 29 tests passing in
every process. Integrated Rust measured **+7.50% wall time** and **+10.52% child
CPU** against the same package's JavaScript CSS backend; every block favored JS.
The 2% parity target is not met and JavaScript remains the default.

The sampled guard recorded no conflict under its frozen predicate. This is not
an isolated-machine result: desktop, VM and indexing work remained, and a source
formatter reached 61.2% CPU outside the guard's predefined compute-name list.
The per-block warmups also differ from the older uninterrupted protocol; do not
treat differences between their percentages as a controlled improvement.
Post-run review also found a Vitest runner dependency resolved outside the
captured consumer dependency manifest. No change was observed, but complete
transitive identity was not certified. These are observed timings, not a fully
pinned parity acceptance gate.

The separate object-versus-compact study stopped on a real test failure after
six complete blocks. The seventh block's object-arm warmup passed 28/29 tests;
the radio selection test failed after about 26.4 seconds. Independent system
logs then confirmed idle sleep during that test, matching a 26.13-second excess
of wall over monotonic time. No aggregate is accepted; the original fatal study
is preserved. This does not establish a product defect. A new prospective run
must inhibit idle sleep and capture the complete dependency closure. See the
[receipts, block deltas and
load qualifications](css-resumable-packed-2026-11-29.json).
