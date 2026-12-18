# Historical README benchmark notes

The [final 0.8.11 host npm comparison](css-npm-4ad6519a-2026-12-17.md)
measures exact source `4ad6519a` with native-only JavaScript versus Rust CSS in
packed Vitest, heavy 9,600-call getComputedStyle Vitest and synthetic 200-card
cold/warm workloads. All common assertions passed; Rust was slower in all three.
JavaScript stays the default. The report retains the richer Rust CSS sentinel
success, JavaScript's existing sentinel failure and host/platform limits.

Archived on 2026-12-02 from the README at `dfce660f`. These are historical
workloads, candidates and target statements, not current defaults or release
acceptance. Do not combine gains from different studies. Use the
[current performance guide](../PERFORMANCE.md) for recent comparisons.

## CSS experiments


The [initial packed Vitest measurements](css-opt-in-2026-11-27.json)
compare selector reuse and shared-addon loading. Later experiments reduced
[equality and native request overhead](css-equality-native-hit-2026-11-27.json).
The [singleton cascade experiment](css-singleton-selection-2026-11-27.json)
avoids sorting single-candidate declarations. The [latest keyword and scope-root
experiments](css-keyword-scope-roots-2026-11-28.json) avoid tokenizer
setup for plain ASCII identifiers and heap allocation for unscoped roots, while
preserving validation and fallback behavior. Combined native-workload CPU fell
7.99% (7/7 ABBA block wins). Packed Vitest measured 2.55% lower matched median wall
time (5/7 wins); adding keywords to scope-root alone was effectively flat in the
packed suite but reduced native-workload CPU by 2.00% (6/7 wins).
The [bounded native success-cache experiment](css-exact-success-cache-2026-11-28.json)
retains up to eight exact successful requests under the existing byte limits and
owner/token checks. Authentic native-workload CPU fell 11.55% (7/7 ABBA wins),
with 50 cache hits instead of 13. Packed Vitest was effectively flat: 0.36% lower
matched median wall time (4/7 wins). A fresh same-package comparison measured
Rust 7.79% slower than legacy JS; its final JS run had a retained load outlier.
These separate-window results do not establish performance parity or a stable
whole-suite speedup. The CSS default remains JavaScript.

The [fresh post-integration comparison](css-accepted-b2-vs-js-2026-11-28.json)
measures commit `b2eed4ed`, including projection reuse and the refined template
envelope, using the same installed package and 29 tests. Each mode used seven
ABBA blocks against JavaScript:

| Rust CSS mode | Whole-suite wall gap vs JS | Child CPU gap vs JS |
| --- | --- | --- |
| Default wire transport | +8.95% | +12.38% |
| Context-template requests | +10.65% | +14.71% |
| Native-state results | +7.61% | +11.06% |

All tests passed. Large timing outliers are retained in the receipt. Owned builds
were paused, but shared desktop/VM activity remains a limitation. Separate windows
do not rank protocols or establish a regression against the
[earlier measurements](css-protocols-vs-js-2026-11-28.json).
The 2% wall-time target remains unmet; JavaScript stays the default.

The [projection-reuse change](css-projection-reuse-2026-11-28.json)
independently reduced native replay CPU by 1.32% and packed wall time by 0.87%
versus the preceding Rust build (six of seven ABBA wins each). It applies to the
explicit native-state result protocol.
The [template-envelope refinement](css-template-envelope-2026-11-28.json)
cut isolated serialization CPU by 20.27% and full native replay CPU by 1.54%,
with packed timing effectively flat. It uses the existing request-template opt-in;
these independently measured gains must not be added to the projection results.
The two optimized protocols cannot yet be combined in the release. A local combined
candidate showed no clear incremental CPU gain over `b2eed4ed` and remains unmerged.
The [fresh hotspot profile](css-hotspots-accepted-b2-2026-11-28.md)
separates packed JavaScript capture/matching/encoding from native declaration,
matching-map and metadata costs, and defines five next experiments with correctness
controls. It does not establish another speed improvement.

The [archived metadata-streaming experiment](../RETIRED-NOTES.md)
subsequently reduced native replay CPU by 11.81% (7/7 ABBA wins), with packed wall
time 0.59% lower and child CPU 0.87% lower (6/7 wins). The same six metadata outputs
required 65.04% fewer allocations and 61.55% fewer cumulatively allocated bytes.
These gains are relative to the preceding Rust build; the native replay excludes
DOM capture and JavaScript request preparation. The later native-assembly option and complete-prefix reuse are described below;
other architecture candidates remain experimental. JavaScript stays the default.
The [complete-prefix reuse comparison](css-style-prefix-reuse-2026-11-29.json)
measured 10.38% less native replay CPU and 18.46% fewer allocation calls in separate
controls. Packed Vitest was 0.99% faster with 0.82% less child CPU (6/7 wins).
Both arms used the same assembly protocol; this is not a new JS-parity result.

A fresh same-package comparison of the accepted build measured Rust with
`native-state-v1` results at 8.83% more wall time and 11.70% more child CPU than
JavaScript across seven ABBA blocks. The 2% target remains unmet; see the report
for the separate protocol, coverage and host-load qualifications.

`cssBackend: 'rust'` opts into the shared Rust computed-style engine while keeping
`domBackend: 'js'`. The CSS default remains `'js'`; this is independent of the
full Rust DOM integration described above. Missing or incompatible CSS artifacts
produce an explicit error rather than silently changing the selected backend.

| Entry point | Rust CSS opt-in |
| --- | --- |
| npm runtime | `createEnvironment(html, { cssBackend: 'rust' })` |
| Vitest config | `test.environmentOptions.turboDom.cssBackend = 'rust'` |
| Jest config | `testEnvironmentOptions.turboDom.cssBackend = 'rust'` |

Rust CSS can also use `cssRequestProtocol: 'context-template-v1'` to retain successful context data natively and reduce repeated request transport. It requires native support and `cssResultProtocol: 'wire-v1'`; combining it with native-state results fails explicitly. Defaults remain unchanged. See the [request protocol contract](../native-css-request-protocol.md).

Rust CSS also supports `cssRequestProtocol: 'native-assembly-v1'` with either result protocol. It assembles target contexts in Rust and can reuse complete computed prefixes under exact validation and cache limits. This is opt-in; see the [assembly contract](../native-css-request-protocol.md#native-request-assembly).

Rust CSS also accepts the explicit `cssResultProtocol: 'native-state-v1'` option.
It retains resolved styles natively and projects CSSOM without transferring the
full result back through JavaScript. The default `wire-v1` protocol preserves the
existing resolve/serialize callbacks. This is one Rust CSS engine with two result
protocols, not another backend; see [the protocol and callback contract](../native-css-result-protocol.md).
Missing native-state capabilities fail explicitly. The isolated native replay
used 5.12% less CPU (7/7 ABBA wins); packed suite wall/CPU were effectively flat,
so this does not establish Rust-versus-JavaScript performance parity.

Repeated Rust CSS reads reuse selector inputs only after freshly capturing and
validating the complete matching input. DOM, stylesheet, state, shadow-tree and
owner changes retain their invalidation checks. With an unresolved explicitly
native parser, Rust CSS can load one combined parser/CSS addon; existing parser
selections and injected bindings are left intact. A combined addon initialization
error can therefore surface during parsing instead of the first style read.


## Earlier benchmarks

### Single-compound selector matching (2026-11-26)

The held N-API CSS build with direct single-compound matching took 2.23% less
wall time than the preceding Rust build in the packed Vitest suite (four of
seven ABBA blocks faster). Repeated DOM capture used 4.06% less CPU. In a
separate comparison with legacy JS the candidate took 10.69% more wall time;
legacy JS won all seven blocks. All 110 observed style results matched the
previous Rust build byte for byte.

[Individual runs and capture measurements](../../tools/acceptance/packed-vitest-296/results-2026-11-26-selector/RESULT.json)

### Packed N-API selector-answer reuse (2026-11-26)

The held Rust CSS build retained selector answers on the prepared model for 97
of 110 style reads. Request traffic fell from 1,857,987 to 370,456 bytes,
including token arguments. All 110 style results matched byte for byte. Across
seven ABBA blocks the combined capture and transport changes took 0.31% less
wall time than the previous Rust build (four blocks faster). The candidate took
10.71% more wall time than legacy JS, which won all seven blocks.

[Artifact hashes, checks and timings](../../tools/acceptance/packed-vitest-296/results-2026-11-26-retained/BENCHMARK.json)

### Packed N-API empty-child capture (2026-11-26)

The Rust CSS validation build can skip copying an empty child array during DOM
capture. The 28-test packed Vitest workload hit that case 657 times in 110 style
reads. Median process wall time fell 0.45% across seven ABBA blocks, with four
blocks faster. Summed test callback time rose 0.57%. A separate experiment that
preclassified selector guard descriptors took 0.20% more wall time at the median.
The integrated capture patch adds an intrinsic guard. That revision passed
1,144 tests with 100% line coverage and 97.34% branch coverage. The timings
above refer to the pilot before the final guard refinement.

[Per-block timings and package file hashes](../../tools/acceptance/packed-vitest-296/results-2026-11-26-empty-children/BENCHMARK.json)

### Packed N-API after inheritance-chain assembly (2026-11-26)

Across seven ABBA blocks, the packed Rust CSS candidate with the `aa69a733`
adapter took 13.69% more wall time than the preserved legacy JavaScript
CSS build at the median. Median process times were 1.537 s for Rust and
1.396 s for legacy JS. Rust won 0 of seven blocks. Both packages passed
the same 28 tests in every timed process. The Rust CSS preflight passed separately.

[Raw timings, fixture and package hashes](../../tools/acceptance/packed-vitest-296/results-2026-11-26-chain/LEGACY.json)

### Rust CSS capture CPU (2026-11-26)

On the packed N-API candidate, 100 repeated DOM captures used 14.1% less CPU
than the previous Rust build at the median. 7 of seven ABBA blocks improved by over 0.5%.
The fast path checks that an ordinary element has the original prototype chain
and lacks four optional selector-state fields. Elements with any of those fields
still go through the full descriptor checks on every capture.

Before a final helper extraction, the 28-test Vitest benchmark took 4.43% more wall time
than the previous Rust build and 14.12% more than legacy JavaScript
at the median. System load varied substantially during the process timings.
Separate unfiltered acceptance passed all 29 compatibility tests
and the Rust CSS check on both N-API and WASM. The default switch is pending.

A second seven-block run used the final packed N-API candidate throughout.
For 100 captures it used 15.08% less CPU (7/7 blocks improved by over 0.5%).
Across the 28 Vitest tests it took 1.14% less wall time than the previous
Rust package and 9.71% more than legacy JS at the median.
[Final-build rerun timings](../../tools/acceptance/packed-vitest-296/results-2026-11-26-capture/RETRY.json)

[Timings and package hashes](../../tools/acceptance/packed-vitest-296/results-2026-11-26-capture/RESULT.json) · [Capture workload](../../tools/acceptance/packed-vitest-296/results-2026-11-26-capture/capture.mjs) · [Candidate delta against the previous Rust package](../../tools/acceptance/packed-vitest-296/results-2026-11-26-capture/candidate.patch)

### Packed Vitest after selector collection and encoding changes (2026-11-26)

The packed Rust CSS candidate includes the matching changes from `8137bae4`.
The previous Rust package includes the routed-request changes from `06a799d4`.
The legacy package uses JavaScript for CSS. Each comparison ran five ABBA
blocks with fresh single-worker Vitest processes on the same 28 tests. The
time columns give medians across ten processes per package. The last column
gives the median within-block change in process wall time.

| Mode | Comparison package | Comparison (s) | Rust candidate (s) | Change |
|---|---|---:|---:|---:|
| N-API | Previous Rust | 1.737 | 1.714 | +0.29% |
| N-API | Legacy JS | 1.502 | 1.688 | +12.04% |
| WASM | Previous Rust | 1.909 | 1.914 | -0.26% |
| WASM | Legacy JS | 1.518 | 1.951 | +28.59% |

On N-API, isolated measurements across the 13 selector rebuilds showed 9.8%
less time collecting unscoped matches and 12.0% less time encoding answers.
Each stage improved in seven of seven comparisons. Separate packed acceptance
runs passed all 29 compatibility tests and the Rust CSS check on each backend.
The release keeps the existing CSS default.

[Benchmark timings and package identities](../../tools/acceptance/packed-vitest-296/results-2026-11-26-matching/RESULT.json)

### Packed Vitest before and after the Rust CSS switch (2026-11-26)

The [packed consumer fixture](../../tools/acceptance/packed-vitest-296/README.md)
runs the same 28 React, Testing Library and forms tests in each environment.
Each measurement uses fresh Vitest processes, one worker, one warmup per
environment and five rotated rounds. Times are total process wall times.
Lower is faster.

| Environment | Before median (s) | Before min–max (s) | After median (s) | After min–max (s) | Median change |
|---|---:|---:|---:|---:|---:|
| happy-dom | 1.774 | 1.740–1.807 | 1.909 | 1.873–1.923 | +7.6% |
| jsdom | 2.806 | 2.728–2.966 | 2.961 | 2.908–3.189 | +5.5% |
| turbo-dom (native) | 1.382 | 1.337–1.488 | 1.892 | 1.841–1.928 | +36.9% |
| turbo-dom (WASM) | 1.392 | 1.368–1.402 | 2.191 | 2.143–2.228 | +57.4% |

The turbo-dom baseline uses the legacy JavaScript CSS engine. The measured candidate
used the shared Rust CSS engine by default and passed the public CSS regression
and all 29 compatibility tests in both modes. The release branch retains the
JavaScript CSS default. Both control environments were
slower in the second window too. The measured changes compare the packed
candidates end to end and include startup, parser and runtime costs.

[Before results](../../tools/acceptance/packed-vitest-296/results-2026-11-26/RESULT.json)
and [after results](../../tools/acceptance/packed-vitest-296/results-2026-11-26-after/RESULT.json)
include per-process reports, machine and dependency versions, and artifact
identities. See the [packed candidate receipt](../../tools/acceptance/packed-vitest-296/results-2026-11-26-after/PACKED-ACCEPTANCE.json)
for the public Vitest results.

### Matched Vitest rerun (2026-11-26)

The [paired runner](../../tools/acceptance/packed-vitest-296/benchmark-paired.mjs)
alternated the legacy package and the optimized Rust candidate in the same
window, with the exact same fixtures and resolved dependencies. Each mode had
five adjacent pairs and passed the same 28 tests in every timed process.

| Mode | Legacy median (s) | Optimized Rust median (s) | Median paired change |
|---|---:|---:|---:|
| N-API | 1.767 | 2.024 | +20.9% |
| WASM | 1.741 | 2.184 | +35.1% |

The Rust candidate was slower in every pair. The paired change is the median
of the five within-pair ratios. See the [matched receipt](../../tools/acceptance/packed-vitest-296/results-2026-11-26-matched/RESULT.json)
for exact package manifests, all timings, and the two passing CSS preflight
checks.

### Rust CSS profiling and reuse pilot (2026-11-26)

Vitest worker profiles attributed 256 ms of sampled time to Rust-backed
`getComputedStyle` on N-API and 541 ms on WASM. Selector matching accounted
for 66 and 77 ms, respectively. The cascade request, including transport,
accounted for 56 and 128 ms. WASM also spent 107 ms on compile and preparation
and 57 ms loading the CSS backend. These are sampled times across seven
profiled test workers per mode.

An unpublished prototype reused matching data for identical selector inputs.
It passed the CSS preflight and all 28 timed tests. The five-pair median
was 2.1% faster than the previous Rust candidate on N-API and 1.3% slower on
WASM. Compared with the legacy JavaScript package, its five-pair medians
were still 11.3% slower on N-API and 29.7% slower on WASM.

See the [worker profile summary](../../tools/acceptance/packed-vitest-296/results-2026-11-26-hotspots/PROFILE-SUMMARY.json),
[pilot versus legacy](../../tools/acceptance/packed-vitest-296/results-2026-11-26-hotspots/PILOT-VS-LEGACY.json),
and [pilot versus the previous Rust build](../../tools/acceptance/packed-vitest-296/results-2026-11-26-hotspots/PILOT-VS-RUST.json).

v0.8.2 re-measurement — darwin-arm64, Node 26.11, 2026-11-10. Higher is faster except
the suite row (ms/file, lower is faster).

| benchmark | turbo-dom | happy-dom | jsdom |
|---|---:|---:|---:|
| realistic suite, 200 files (ms/file) | 0.015 | 1.108 | 3.091 |
| cold per-file construct + query (ops/s) | 172,562 | 675 | 294 |
| parse 56 KB SSR (ops/s, parseBuffer) | 736 | 63 | 70 |
| parse 20 KB real page (ops/s, parseBuffer) | 4,893 | 546 | 469 |
| repeated query throughput (iters/s) | 2,059,250 | 740,421 | 3,909 |

Ratios: ~26x happy-dom / ~72x jsdom on the suite, ~2.8x happy-dom / ~527x jsdom on
repeated queries, ~9–12x on realistic parses. WASM fallback runs at 42–67% of native
parseBuffer. Full results, methodology, load averages and caveats (machine was not
quiet; fixed per-fixture contestant order) in
[docs/BENCHMARKS-history.md](../BENCHMARKS-history.md), which also keeps the v0.1.55
baseline for comparison. 0.7.0's browser-env performance work (measured on a real
React/MUI suite) is listed in [CHANGELOG.md](../../CHANGELOG.md).

## CSS adapter and packaging checkpoints — v0.8.7

These retained measurements came from the old v0.8.7 checkpoint notes. They are
historical source-bound observations, not current defaults or release acceptance.
The current [request contract](../native-css-request-protocol.md#source-ownership-and-capture)
and [shared WASM assembly guide](../../PUBLISHING.md#shared-css-wasm-assembly)
replace the old implementation plans.

### Adapter observation cost and missing original samples

Historical checkpoint wording from `582dd45e3e40c9b6d4bc2b0312ce3f2a8cb902d1`
is retained below. References to its commit and raw receipts describe that old
measurement, not new validation.

Validation: source-hashed Chromium159 selector controls; independent native/WASM/parse-only/bare-host loader and reset controls; CSSOM mutation/retirement controls; React+RTL mutation checks; strict CC9 and the original npm100% line/function and97.3% branch floors. Exact validation receipts accompany the commit. Actual Rust model/default cutover and used-size parity remain separate work.

Performance gate: the original always-observed prototype regressed 300-rule insertion from about21µs to1.108ms; a partial optimization still cost about10× and was rejected. The accepted per-document design measured14.910µs baseline versus15.597µs unarmed (+2.29ns/rule),15.257µs after another document was armed, with zero observation allocations/traps in either unarmed case. Armed opt-in measured241.280µs/300 rules and remains an explicit cost. Repeated React/RTL controls showed no repeatable regression; no zero-cost or speedup claim is made. Historical RED receipts are retained.

Evidence handling correction: the first approximately52× benchmark's raw per-run JSON was accidentally overwritten by a later harness run. Its original summary log and frozen source hashes remain; no raw samples were reconstructed. An independently replayed exact frozen source (hash-verified) measured14.490µs baseline versus694.302µs candidate per300 rules and retains all samples. That replay is labelled separately from the original. Later10× rejected receipts also remain. The harness now writes exclusive, explicitly named/unique outputs.

### Preference and UA checkpoint

Historical checkpoint wording from `92ee8708ec1591966aa07c3dd74f22435d2b14ab`
is retained below; its default and validation statements belong to that source.

Actual native, Node WASM and web WASM controls use Root's computed preferences and
document UA to match the six source-hashed Chrome159 initial/inherited font/color
cases, including inherited Times on the controlled macOS profile. Warm reads use
zero legacy-UA bridge calls, one preferences request and one compilation; reset,
backend/preference identity changes, mutable custom UA and original errors retain
their contracts. Caller context must include preference identity in its environment
key; no factory-cache guard was relaxed.

The canonical probe/cases/oracle live in the binding crate's own test fixtures and
are shared by npm and Native tests without duplicate JSON. This commit excludes the
separate Native wrapper source. Full Node tests and original coverage floors pass;
exact counts, dependencies and source/artifact hashes are in the adjacent receipt.
The runtime default and private capture authority are unchanged.

### Shared CSS WASM package-size checkpoint

This source-only review was introduced in
`760214ac34dff7135f03fc9bd82e3a7f0b645528`; its measured prototype and follow-up
remain separate from current publishing gates.

No runtime/default switch, publication, registry access or Rust/WASM compilation was performed. The private follow-up implements build-time shared assembly; TypeScript checks use cached TypeScript5.9.3. Review base: `329347f2e514cb488c8a7ef5b22c5f0246e1faa7`. This is a measured host prototype, not a validated ten-native-artifact release.

The prototype co-located the existing generated Node loader as `css-wasm/turbo_dom_css.node.cjs`, existing generated web loader as `css-wasm/turbo_dom_css.web.mjs`, and ONE `css-wasm/turbo_dom_css_bg.wasm`. The initial prototype retained exact loader bytes. The validated follow-up changes precisely one leading `@ts-self-types` comment per generated loader, as explicitly authorized; all executable body bytes remain identical. Original/output and runtime-body SHA256 receipts are stored in the generated shared manifest. Both already resolve the same sibling WASM basename; explicit extensions settle CommonJS/ESM interpretation without rewriting engine code. Separate wrapper instances/memories remain separate; sharing a file does not permit cross-backend pointers or class objects.

Actual input CSS native SHA256: `c808daf506c0ac1a380dded2d8a20aa9eac2ab73c9f7ecb735d79a90120d9787` (19,941,376 bytes). Both input WASM files have SHA256 `5c4af4da0bd4c14315fc82d98b6422e2b1355a6a1f035404fcc66a33640fa33b` (15,867,677 bytes each). Generated Node/web loader files are 14,026/16,930 bytes.

| Actual host npm tarball | gzip bytes | unpacked bytes |
| --- | ---: | ---: |
| Original 329 packaging | 23,895,431 | 55,812,021 |
| Shared WASM prototype | 16,863,028 | 39,941,697 |
| Reduction | 7,032,403 | 15,870,324 |

These include the same actual Darwin-arm64 parser/native payloads, parser WASM, source, licenses and package metadata. No other-platform binary was invented. Tarballs were built with `npm pack --ignore-scripts`, not publishing hooks or a compiler. This is packaging size attribution, not a cold-start measurement.

Both concrete generated loaders pass ABI1/version0.8.7 plus real compile/prepare/resolve assertions: var fallback blue, 2em→32px, background longhands, declared text decoration, and dispose/retained-byte behavior. The Node loader runs with no native `.node` imports. The web default initializer resolves the expected shared sibling URL; an in-memory test fetch serves actual bytes with application/wasm. This verifies URL semantics without network/browser equivalence claims.

Evidence and reproducible scripts: `.evidence/dedup-review/{prototype.py,probe.mjs,PACKS.json,node-GREEN.json,web-GREEN.json}` in the isolated review worktree. Before/after tarballs are there too. Copies, not original artifacts, were changed.

The shared assembly and its fail-closed wrapper/declaration checks are documented
in the publishing guide. The old optional native CSS platform-package design was
not shipped or measured across the platform matrix; its proposed package names
and old release ordering are not current publishing instructions. No native CSS
sidecar download or install is added by shared WASM assembly.

Final source-owned host tarball: **16,864,004 compressed / 39,948,638 unpacked bytes**, versus original **23,895,431 / 55,812,021**. Includes audited type-reference comment changes and generated provenance metadata; differences from the initial prototype are metadata/types, not another WASM. Both actual backend probes and strict cached TypeScript5.9.3 NodeNext checks passed. `python3 -m unittest discover -s scripts -p 'test*css*.py'` passes23 tests, including comment drift, snippet/import refusal, unequal WASM/declarations, artifact changes, duplicate payload rejection and multi-directory replacement rollback. Full platform release matrix remains unmeasured/RED.


## v0.8.9 CSS workload caveats

The removed release-candidate plan at `0086c1875` also retained the following
workload-specific qualification. It is an old measurement summary, not a current
backend comparison or a replacement for the source-bound experiments above.

The `cssBackend: 'rust'` path was ~+14% wall / +18% cpu slower than the js backend at v0.8.8
on a real vitest suite. 0.8.9 narrows the *wall* gap, but the backend is **not at parity**, and
the gap widens with how CSS-heavy the suite is. On the `bench/vitest-css` harness (one worker,
v0.8.9 js vs rust): a normal `test-vitest` suite runs rust ~1.1× wall / ~1.1× cpu with the
**DOM/CSS tests-phase ~2× the js backend**; a getComputedStyle-heavy suite runs rust ~1.7× wall
/ ~1.5× cpu with the **tests-phase ~4×**. Total wall is diluted by vite transform + env setup
(~0.75 s/run, backend-independent, ~70% of a js run), so the wall multiple is load-sensitive and
smaller than the execution multiple — earlier "roughly a wash" readings came from lighter suites
on a less-loaded machine. Because the DOM/CSS **tests-phase stays ~1.7–4× the js backend**
depending on CSS load, **`cssBackend` stays `'js'` by default** — rust remains opt-in.
