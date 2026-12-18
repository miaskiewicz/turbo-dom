# v0.8.11 release notes

Status: unreleased. These notes describe reviewed release source through
`6d5ab1f1f`, including strict UTF-16 error recovery, linked canvas capture,
trusted touch, bounded native image/video readback, npm parity and traversal fixes, and corrected LLVM source
mapping. The native layout performance additions below cover `373c6b00e` and
its helper refactor `5046c2b77` separately. This is a source inventory snapshot; active validation keeps its own
frozen inputs. Final
source-matched CI, coverage, platform/artifact and downstream receipts remain
separate release gates. Earlier local consumer results and WPT packets apply only
to their recorded inputs. This document does not authorize publication.

## Source and validation scope

The latest actual 451-variant five-lane run used frozen source
`4ad6519a211d9ac2b7e0b31e2d207eead64fe99d`. Its report and offline packet are
local evidence at `.evidence/dom-wpt-final-4ad6519a2/`; they are not a
checked-in packet. The [prior checked-in packet](../harness/dom-wpt/evidence/v0.8.11-6d5ab1f1f/README.md)
uses `6d5ab1f1fe56132f52de94fc039cb0deda6622e2`. Both retain separate raw results,
conservative host qualification and strict expected failures.
See [the exact results below](#completed-451-variant-measurement).
A documentation refresh is not a new run, build or coverage receipt.
The [earlier interim five-lane packet](evidence/dom-conformance-v0.8.11/post-guard-08859b401/README.md)
uses `08859b401`: all 451 sources completed; npm and Rust Chrome-mode raw
named/status/resource multisets match pinned Chrome (52,218 PASS, 319 FAIL).
Both strict lanes retain 192 reviewed expected raw failures, zero unexpected
failures and zero XPASS. These are historical local results with adapter limits,
not full host certification, final-source validation or release acceptance.

## Coverage closeout status

The user authorized line-coverage floors of **99.75% for layout default and
all-features**, and **99.9% for raster default, AVIF and JXL**. Browser-env retains
its 97.6% floor; its previous measured result was 97.634%. At the user's direction,
the closeout uses retained full reports plus focused proof instead of new full
coverage runs. No new browser-env run was requested or performed.

A confirmed LLVM source-mapper false pass invalidated reliance on earlier
uncorrected layout/raster rates. The reviewed
[source-pinned installer](../scripts/install-tarpaulin-ci.py) applies the mapping
correction. The figures below distinguish archived actual measurements from
conditional projections; they are not fresh CI passes or final-source full gates.

| Lane | Retained full-report counts | Focused proof / old-universe projection |
| --- | --- | --- |
| Layout default | 29549/29626 | Seven historical-zero hits: 29556/29626 = 99.763721% |
| Layout all-features | 30377/30461 | Ten historical-zero hits: 30387/30461 = 99.757066% |
| Raster default | 6889/6903 = 99.797190% | Conditional exclusions and measured hit: 6890/6896 = 99.912993% |
| Raster JXL | 6915/6929 = 99.797951% | Conditional exclusions and projected hit: 6916/6922 = 99.913320% |
| Raster AVIF | 7175/7185 = 99.860821% | Conditional exclusions and projected hit: 7176/7178 = 99.972137% |

Layout's twelve focused tests passed. Of the ten all-feature historical-zero
hits, **seven are production lines and three are test reference helper lines**
retained by the historical qualified mapper. Two approved guard exclusions are
separate denominator changes, not executed-line claims. The v4 all-feature
single-test map measured 30459 lines (old 30461 minus two guards); applying that
mapping conditionally gives 30387/30459 = 99.763617%. No v5 whole-universe report
was run. Default lib-only mapping measured 29698, including 76 additional existing
perf/SVG traces and removing two guards, rather than the expected 29624. That
integration-versus-lib denominator drift remains unexplained. A default
guard-adjusted denominator of 29624 is conditional, not a measured final total.
See the [local focused layout receipt](../.evidence/layout-focused-20261218/v5/README.md).

Raster's one focused default test passed and measured `paint_svg.rs:184` once.
Archived LLVM evidence supports excluding seven occlusion rows; two scene rows
remain because one mapped function copy was unexecuted. The feature-lane hit
additions above project identical production bodies, rather than measuring fresh
JXL/AVIF execution. Removing four inactive AVIF source-fallback denominator
artifacts in default/JXL would give 6890/6892 = 99.970981% and
6916/6918 = 99.971090%, respectively. Even without projecting feature hits, the
conditional exclusions plus inactive correction give default 99.956471%, JXL
99.956635% and AVIF 99.958206%. Exact signature/alias eligibility still requires a
qualified tool replay; none was performed. See the [local raster report](../.evidence/raster-focused-c262823/REPORT.md).

The original raw failure receipts and earlier AVIF whole-binary timeout remain
retained; the later archived counts above do not erase them. Focused proof and
conditional arithmetic exceed the authorized floors under their stated inputs,
but do not establish a fresh complete coverage gate. Core/parser historical 100%
reports, changed-code branch controls, npm coverage and WPT measurements remain
separate source-bound evidence. No whole-release 100% line-and-branch or final CI
pass is claimed. Platform/artifact and other release acceptance checks remain
separate.

## Changes

### Latest release additions

- Reduce repeated word splitting, text advance measurement and eligible style cascade work. See [native layout performance](#native-layout-performance) for the controlled benchmark and source-bound coverage limits.

- Add native lazy image-pixel resolution and same-size, zero-offset image/video `drawImage` readback for verified source-over pixels. Pending sources are no-ops; unsupported composition withholds exact pixels. Metadata reads do not force decode. See [the canvas host contract](dom-conformance/canvas-capture.md).
- Recheck native touch compatibility hits against live documents, respect disabled-button and modal inert boundaries, and keep activation/focus policy with the host. See [trusted touch input](../crates/turbo-dom-browser-env/README.md#trusted-touch-input).
- Link canvas offscreen backing stores to their original placeholders; provide paint-driven capture tracks with owned VideoFrames, frame requests, lifecycle and origin-clean checks. Native hosts must drive paint, supply proved pixels and integrate serialization. The npm CPU path is bounded. Worker transfer and arbitrary clone graphs remain unsupported. See [canvas behavior and host limits](dom-conformance/canvas-capture.md).
- Add trusted native touch ticks through `host_touch`, plus a bounded npm host input path. Hosts own hit testing, frame routing, activation, focus and gesture policy; guest dispatch stays untrusted. Initial shadow-tree hits remain unsupported. Chrome/spec contact batching is an explicit recorded policy. See [touch controls](dom-conformance/touch-contact-batch.md) and [native integration](../crates/turbo-dom-browser-env/README.md#trusted-touch-input).
- Preserve deliberately empty select state, setter conversions and selection reconciliation; compare attached Attr nodes by private owner order; correct range-input decimal grid rounding. These targeted fixes do not close the remaining range precision/serialization issue.
- Install privately branded canonical URL/query/text-codec globals in bare and worker realms, retain owned image-source notifications and expose a zero-area virtual Screen. Screen orientation locking is not a physical display service. See the [migration guide](MIGRATION-v0.8.11.md).


The final scoped additions preserve literal flex shorthand/longhand cascade and
indefinite zero-percent bases in automatic-height columns; add separately labelled
sampled overwrite proofs in shared native opacity buffers; and discover admitted
PNG requests through native insertion/adoption. Shared-buffer diagnostic alpha is
not original page alpha. Stream-parser and detached-clone/cache-hit timing remain
outside the PNG discovery contract. These additions do not establish final-source
validation or complete the broader deferred feature areas.

- Fix npm `new DocumentFragment()` ownership (#665), screenshot viewport-height flex layout (#664), and `prefers-color-scheme` and `forced-colors` media evaluation (#660, #663).
- Resolve logical sizes and insets in the cascade and layout, including bounded variable and layer handling (#662).
- Correct Path2D copy branding and constructor coercion (#658); support WHATWG TextDecoder encodings and streaming without replacing a host codec (#659).
- Improve constructed event and Window specimen parity (#648), including MessageEvent Window and MessagePort source conversion. Genuine ServiceWorker sources remain unsupported.
- Improve observer margins, counter descriptor handling, CanvasImageSource branding and bounded CanvasPattern replay (#656). Genuine bounded OffscreenCanvas/VideoFrame sources and admitted data-URL PNG pixels now have lifecycle and conversion guards. General providers and unsupported raster cases remain explicit limitations.
- Add bounded transformed fixed-owner layout profiles for block, flex and grid cases (#661). Admitted profiles extend to selected inline owners, flex wrapping/alignment, automatic heights and explicit/implicit/repeated/fractional grid tracks. The entry points retain source/host proof, live invalidation and explicit unsupported failures.
- Expose bounded native layer, frame and visibility evidence (#640). Native text/source records, coherent host adapters and bounded affine/vector/cubic clip/scroll observations extend this surface. Raster adds separately admitted sampled alpha and actual opaque-overwrite evidence, including bounded clipped, vector, translucent-solid and opacity-group profiles. These are not a complete browser frame census, clip chain, visibility or paint-order guarantee.
- Improve bounded SVG geometry, animated lengths and SMIL sampling (#650). Unsupported geometry and timeline cases do not imply general SVG parity.
- Add per-document/current-standard versus recorded-Chrome DOM policy, genuine npm token-list and legacy/table interfaces, private tree/attribute backing, and targeted clone/import, namespace, traversal, selector, listener and collection fixes.
- Add a qualified optional native HTMLCollection bridge selected by `collectionBackend: 'auto'` only with its admitted Node/macOS payload and built-in native parser. Other paths retain JS; NodeList and NamedNodeMap are unchanged by this bridge. Observable auto-activates only for ordinary Windows with an actual native parser and a genuine supported host.
- Expand source-bound WPT measurement, real-realm routes and private assertion/registration guards. Exact standards-versus-WPT conflicts are classified without rewriting original assertions or raw statuses. The five-run measurement at `1b6451543` is retained; the historical sweep rerun and release gates remain pending.

Collection release packaging now has a separate Darwin-only API2 artifact and
receipt family. Promise packaging has a separate four-target ABI147 inventory;
its loader checks known zero pointer-compression/sandbox flags before load.
These changes follow the measured `1b6451543` source. The old five-run results
remain source-bound; exact-head release checks and actual remote runner/full
assembly validation are still pending. See [publishing inventories](../PUBLISHING.md#optional-native-host-release-inventories).

## Native layout performance

The layout changes introduced in `373c6b00e` and refactored in `5046c2b77`
avoid splitting words that need no split, reuse run-local space and pair advances,
and reuse eligible computed styles within one cascade. Font, spacing, namespace
and style boundaries remain part of admission; these caches do not provide
persistent incremental layout or a new public API.

A local research comparison used turbo-html2pdf `3147d9816` with stock DOM
`1729f26f9` versus the combined five-file layout patch, before the production
helper refactor. One ABBABAAB round used fresh workers, 10 warmups and 20
measurements per document and mode in each block. Warm mode reused compiled
programs and fonts; cold mode compiled each document with raw font faces.
Process startup, font-file reads and module loading were outside the interval.
The median of four block p50s showed these render-latency reductions:

| Document | Warm | Cold |
| --- | ---: | ---: |
| Invoice | 25.11% | 18.00% |
| Report, 100 rows | 29.00% | 26.99% |
| Legal | 26.78% | 27.74% |
| Mixed | 28.74% | 24.82% |

All 32 adjacent comparisons favored the combined patch, and 128 PDF guards
matched the frozen control byte for byte, including page counts and diagnostics.
All 1,280 measured renders were retained. This single local round has limited
repeatability evidence and recorded OS activity. It compares native stock and
combined paths only: it is neither a jsPDF comparison nor a universal speedup or
final-package benchmark. The retained consumer evidence is
`turbo-html2pdf/.evidence/html-perf-experiments-1729/combined/REPORT.md`, with
`combined.patch`, artifact hashes and `run-combined/summary.json` beside it.

The separate changed-code receipt at
`.evidence/layout-perf-combined-3e62/refactor/receipt.json` binds production source
hashes and the unit binary for `5046c2b77`: 200/200 changed lines and 56/56
compiler-measured boolean branch arms were covered; eight performance unit tests
and one namespace control passed with no failures or ignored tests. The earlier
full unit run at `373c6b00e` passed 1,062 tests. LLVM did not emit all pattern,
iterator or implicit error-arm categories; behavioral differential and boundary
controls supplement those categories, without a claim of measured 100% coverage
for them. These receipts do not certify later source, whole-crate branch coverage
or completion of final release gates.

## Deferred to v0.9.0

Later known gaps remain tracked separately: [#684](https://github.com/miaskiewicz/turbo-dom/issues/684) named iframe WindowProxy behavior; [#685](https://github.com/miaskiewicz/turbo-dom/issues/685) fatal ISO-2022-JP decoder recovery; [#686](https://github.com/miaskiewicz/turbo-dom/issues/686) selection newlines; [#687](https://github.com/miaskiewicz/turbo-dom/issues/687) stale `isContentEditable` caches; [#688](https://github.com/miaskiewicz/turbo-dom/issues/688) programmatic focus; and [#689](https://github.com/miaskiewicz/turbo-dom/issues/689) remaining range precision/serialization. Targeted fixes in this release do not imply those issues are closed.


- [#667](https://github.com/miaskiewicz/turbo-dom/issues/667): remaining SVG geometry, animation and host integration.
- [#668](https://github.com/miaskiewicz/turbo-dom/issues/668) and [#674](https://github.com/miaskiewicz/turbo-dom/issues/674): remaining complex transforms and fixed-owner cases outside the explicitly admitted flex/grid, inline, auto-height and track profiles.
- [#669](https://github.com/miaskiewicz/turbo-dom/issues/669): remaining bounded counter-style math.
- [#670](https://github.com/miaskiewicz/turbo-dom/issues/670): complete frame-aware layer and visibility evidence.
- [#671](https://github.com/miaskiewicz/turbo-dom/issues/671): remaining npm token-list/Web IDL and realm scope beyond the targeted interfaces and same-realm routes delivered here.
- [#672](https://github.com/miaskiewicz/turbo-dom/issues/672) and [#673](https://github.com/miaskiewicz/turbo-dom/issues/673): remaining CanvasPattern sampling and source-provider scope beyond bounded genuine OffscreenCanvas/VideoFrame and admitted data-URL PNG paths.
- [#681](https://github.com/miaskiewicz/turbo-dom/issues/681): radio indeterminate state during adoption.
- [#682](https://github.com/miaskiewicz/turbo-dom/issues/682): remaining fallback collection platform-object semantics and wider runtime/platform scope; the qualified native HTMLCollection bridge does not complete this issue.

## Rust source compatibility

`SnapshotError` adds `VariableComputation` for bounded CSS variable computation failures. Rust callers with exhaustive matches on this enum must add an arm. Static layout APIs report the failure through diagnostics.

## Validation

These notes summarize reviewed source and retained checks. The earlier guarded 401-variant
measurement is the [five-run `1b6451543` archive](evidence/dom-conformance-v0.8.11/full-mode-1b6451543/README.md).
Full host validation, the historical mutation sweep rerun, platform/package
gates and consumer checks remain open. See [the harness](../harness/dom-wpt/README.md)
and its [assertion-proof scope](../harness/dom-wpt/NATIVE-ASSERTION-DELIVERY.md).

### Completed 451-variant measurement

The latest actual run records source
`4ad6519a211d9ac2b7e0b31e2d207eead64fe99d`. Its local report is
`.evidence/dom-wpt-final-4ad6519a2/REPORT.md`; the adjacent `packet/` has a
verifier and three rejected altered-input controls. These files are not included
in the checked-in evidence packet. Fresh preflight verified WPT
`e4262470e942d456c363f674c6b5eec749845aca`, selection SHA-256
`77d1f6c3432f6dd9c09f9a56cc86ac78398a8f75fba57b18bbd09485ee2ea75b`,
and 588 identical resource hashes. Chrome is pinned to 158.0.8127.88.
Each lane completes all 451 variants with zero unsupported outcomes, harness
errors, incomplete cases or timeouts.

| Actual run at `4ad6519a2` | Raw named PASS | Raw named FAIL |
| --- | ---: | ---: |
| Chrome oracle | 52,218 | 319 |
| npm Chrome mode | 52,218 | 319 |
| Rust Chrome mode | 52,218 | 319 |
| npm spec mode | 52,345 | 192 |
| Rust spec mode | 52,345 | 192 |

Both default candidates match Chrome's named status and resource multisets on
all 451 variants, including 319 shared raw failures. The conservative comparison
separately matches 436 variants and retains 15 uncomparable variants for each
engine. Virtual clocks, staged frames, split Window environments and lifecycle
simulation still limit host fidelity. Raw agreement does not erase those limits
or establish a normative DOM coverage percentage.

Each strict lane retains 192 reviewed expected failures as raw FAIL, with zero
unexpected failures, unexpected passes or unverified cases. Chrome's 319 failures
include 192 reviewed current-standard conflict signatures and 127 other raw WPT
failures whose per-case standards review remains pending. They are not all
classified as normative standard conflicts.

The 4ad run retained identical before/after execution closures (6,722 tracked
files, 21,733 npm entries and both generated crate trees), artifact/resource
checks and exact build/SDK identity. Its incremental two-job build is not a cold
or fully hermetic attestation. Runtime overlap with the AVIF corpus is disclosed;
no performance claim is made. Each lane's named status/resource sets also exactly
match the prior 6d5 run. A separate local audit of later `a98d174e8` found no
execution-closure diff, but that later source was not executed. Actual build and
WPT claims stay pinned to 4ad.

The [prior checked-in packet](../harness/dom-wpt/evidence/v0.8.11-6d5ab1f1f/README.md)
binds source `6d5ab1f1fe56132f52de94fc039cb0deda6622e2` and its runtime inputs.
Its separate historical audit covers release `78b62a5864760db3fd3f43480890382489da5293`:
ten changed files contain oracle collector CLI plumbing and metadata pins. The
other 6,703 tracked paths/modes/Git blobs are identical; production, the frozen
selection and execution harness are unchanged. Fixture observations and registry
semantics match after removing only the specified changed digest fields. That
later revision was not rebuilt or executed, and no binary byte-equivalence claim
is made. The initial sandbox-blocked attempt is retained separately; the entire
successful matrix reran with granted localhost access and unchanged budgets.
Final coverage, full host fidelity, platform/package and downstream gates remain
separate.

### Retained guarded 401-variant measurement

All five runs use exact clean source `1b6451543dafead82ffbbcb1d39d1389dd9cd02b`,
WPT `e4262470e942d456c363f674c6b5eec749845aca`, selection SHA-256
`2a3bf3127e6f7b9f613343575af7e1a3c84dcf49a84ec6f905dbd7c4712722c3`,
and pinned Chrome 158.0.8127.88. Each run completes 401 variants with zero host
errors, unsupported variants or timeouts. The archive's portable verifier was
independently checked.

| Run at `1b6451543` | Raw named PASS | Raw named FAIL |
| --- | ---: | ---: |
| Chrome oracle | 46,729 | 319 |
| npm Chrome mode | 46,729 | 319 |
| Rust Chrome mode | 46,729 | 319 |
| npm spec mode | 46,856 | 192 |
| Rust spec mode | 46,856 | 192 |

Both Chrome-mode candidates match all 47,048 raw named statuses, including the
319 shared WPT failures, with no different, missing or extra observations.
Raw matching is not full browser or adapter certification. Qualified comparison
separately records 186 npm and 1,686 Rust matches, with zero qualified differences.
At this source each candidate has 15 uncomparable variants (`failing or duplicate Chrome
test`). npm retains 45,141 provisional observations; Rust retains 43,641.
Do not combine those categories with raw PASS/FAIL.

Both spec runs keep all 192 raw failures. The exact current-standard manifest
classifies 189 PI disputes, two click event type cases and one MathML relList case
as EXPECTED FAIL. At this source, unexpected failures, XPASS, unverified cases and
unscored observations are all zero. EXPECTED FAIL remains FAIL in the raw reports.

This measurement covers local Node 26.11.0 on macOS arm64 with qualified default
native parser, Promise and HTMLCollection payloads, and Rust browser-env on that
machine. The enabled live harness had 1,067 tests: 1,055 PASS, zero FAIL and
12 optional skips at test concurrency two. The initial default-parallel gate had
two native Range baseline deadline failures at the unchanged 12-second limits.
The whole unchanged-source gate then passed at concurrency two with localhost
permission. Both commands and logs remain. Scheduling changed; no test or timeout
budget changed. This does not erase the initial failure or establish its cause.
All eight battery artifacts were then built fresh with source/input hashes and
native payload receipts retained. Other Node versions, WASM/fallback paths,
foreign platforms and complete distribution coverage remain unverified.

This freeze includes the `f745bda03` takeRecords guard and the later canceled-event,
generic eventPath, authored createDocument and PI attribute assertion guards. Their
[route controls](../harness/dom-wpt/takerecords-assertion-guard.test.mjs) and
[createDocument proof](evidence/dom-conformance-v0.8.11/npm-createdoc-contenttype-assertion-guard/README.md)
remain scoped; the full run does not extend them into complete host certification.
The [historical mutation sweep](evidence/dom-conformance-v0.8.11/mutation-sweep-bc12ae6ec/README.md)
has not been rerun at this final guarded source. Prior escape counts remain
historical, not current escape rates. The earlier
[`5dc23323e` archive](evidence/dom-conformance-v0.8.11/full-mode-5dc23323e/README.md)
keeps its original source, rows and receipts.

The [earlier `c5668256d` full run](evidence/dom-conformance-v0.8.11/full-mode-c5668256d/README.md)
and its [bounded twelve-slot npm replay](evidence/dom-conformance-v0.8.11/npm-historical-12-c566/README.md)
remain tied to that source: 10 caught, zero escaped and two unexecuted slots.
Those counts do not validate the current source, other mutation families or all
401 hosts. The original XML hook did not reach replacement calls; later XML late
controls are separate evidence.

The older [bc12 archive](evidence/dom-conformance-v0.8.11/full-mode-bc12ae6ec/README.md)
and [f5 archive](evidence/dom-conformance-v0.8.11/full-mode-candidates-f5f396777/manifest.json)
remain unchanged as historical evidence. Old reports cannot be upgraded by copying
new proof metadata into them. Host checks remain bounded and provisional: sampled
assertion/helper checks are not exhaustive sandbox or continuous whole-body proof.

The [active baseline checklist](DOM-CONFORMANCE-CHECKLIST-v0.8.11.md) links
bounded replays for clone/attributes, traversal, selectors, collections and events.
The [expected-failure manifest](../harness/dom-wpt/strict-expected-failures.json)
binds exact WPT source, resources, variant, name, status/message and standards
evidence. It distinguishes expected failures, unexpected failures, XPASS and
stale/missing evidence without changing WPT or raw reports. The pending PI
proposal is not presented as the current DOM Standard.

The [versioned Chrome profile API](DOM-CONFORMANCE-MODES.md) defaults to
`domConformance: 'chrome'` with `chromeVersion: 'latest'`, meaning the latest
supported profile in this build: major 158, pinned to 158.0.8127.88. It does not
query the network or inspect an installed browser. The registry and resolved profile facts
cover recorded differences, not whole-browser parity.
Local profile controls are retained in the [profile proof](evidence/dom-conformance-v0.8.11/versioned-chrome-profiles/manifest.json).
Other platform behavior remains unverified. Observable now has a
[source-bound default proof](evidence/dom-conformance-v0.8.11/npm-observable-default-host/README.md)
for all14 targeted variants in both profiles on local Node26/macOS. Its optional
species-free host's foreign ABI builds, execution and complete distribution
inventory remain unverified. WASM and unsupported defaults remain without Observable.
Historical stock snapshots do not validate the current default path.

### Reviewed local merges

| Group | Merged scope | Retained checks and limits |
| --- | --- | --- |
| Signals | Abort algorithms before events; private/native reasons and dependent state; timeout coercion; Request reason bridge; idle-composite GC | [Conversion checks](../test/abort-any-conversion.test.mjs), [host interop](../test/abort-host-interop.test.mjs) and [GC controls](../test/abort-gc.test.mjs). These do not close host validation. |
| Moves and form owners | State-preserving `moveBefore`, disconnected moves, and option/label/form owner fixes | [Move regressions](../test/move-before.test.mjs). Historical failing move reports stay historical; `1b6451543` raw matching does not certify the host. |
| OpaqueRange | npm control interfaces, private brands, value offsets, edit/lifecycle tracking and disconnected geometry | [Exact bounded controls](../harness/dom-wpt/oracles/opaque-npm-chrome158.md). Active connected geometry, highlights, hit-testing and user interaction remain unsupported. |
| Text realms | Genuine local constructor/prototype identity and private creation origin across factories, adoption, clone/import and shadow/template paths | [Reviewed source, controls and costs](DOM-CONFORMANCE-EVIDENCE.md#retired-interim-summaries). This is the original Text-only milestone. Later scoped/default Observable hosts have their own bounds; fallback paths, method functions and host builtins still need broader realm validation. |
| Document and FormData | Real anchor interface, bounded form-entry order/ownership, private trusted `formdata` events and construction reentry guard | [FormData proof and limits](evidence/dom-conformance-v0.8.11/npm-document-formdata/README.md). Later [strict document](evidence/dom-conformance-v0.8.11/npm-strict-document/manifest.json) and [XML clone base](DOM-CONFORMANCE-EVIDENCE.md#retired-interim-summaries) checks remain bounded. |
| Private backing and interfaces | Private npm tree/attribute state, genuine legacy/token/table types, namespace-aware clone/import and constructor guards | [Backing proof and retained cost](evidence/dom-conformance-v0.8.11/npm-private-tree-v15/README.md), [legacy clone proof](DOM-CONFORMANCE-EVIDENCE.md#retired-interim-summaries) and [token interfaces](evidence/dom-conformance-v0.8.11/npm-token-attributes/README.md). These do not establish complete Window realm isolation. |
| Collections and exact Node realm routes | Qualified native HTMLCollection platform objects and original fixed-fixture execution in the genuine Node realm | [Native collection scope](evidence/dom-conformance-v0.8.11/npm-native-collections/README.md), [exact XML host](DOM-CONFORMANCE-EVIDENCE.md#retired-interim-summaries) and [Node routes](DOM-CONFORMANCE-EVIDENCE.md#retired-interim-summaries). Matching payloads and private proofs are required; split Window and fallback limits remain explicit. |

The [paired Text realm measurement](evidence/dom-conformance-v0.8.11/npm-text-realm/bench-paired-rebased.json)
records warm environment create/reset at 7.875 → 28.579 µs: **+20.704 µs** (3.63×).
Text creation and scalar clone reads also cost more. Native CSS capture was
unchanged at this measurement resolution. This cost is retained explicitly;
it is not a release-wide performance pass or completion of the later experiments.

## Work checklist

- [x] Review bounded versioned Chrome profile API, default/pinned selection, isolation and retained local controls; other platforms remain unverified.

- [x] Branch from latest origin/main and update release versions.
- [x] Create release notes and changelog stubs.
- [x] Fix #665: DocumentFragment ownerDocument.
- [x] Fix #664: viewport-height flex footer.
- [x] Fix #663: forced-colors media queries.
- [x] Fix #662: logical sizes and insets (turbo-dom controls pass; Surf consumer check remains in the release candidate checklist).
- [x] Deliver bounded #661 profiles; remaining general and complex profiles are tracked by #674 and #668.
- [x] Fix #660: prefers-color-scheme media queries.
- [x] Deliver bounded #656 and #640 work; remaining scope is tracked by #669, #670, #672 and #673. #648, #658 and #659 are fixed; remaining #650 work is tracked by #667.
- [x] Download and verify the pinned Chrome 158.0.8127.88 oracle.
- [x] Use the pinned oracle for behavior controls.
- [ ] Run final local tests and release checks on the candidate; targeted gates above do not complete this step.
- [x] Merge the reviewed signal, move, OpaqueRange, Text realm and Document/FormData groups listed above.
- [ ] Merge remaining reviewed feature branches; keep held WIP isolated.

- [x] Build an initial DOM WPT measurement harness.
- [x] Complete the latest five frozen 451-variant lanes at `4ad6519a2` (local report/packet), retain the prior checked-in `6d5ab1f1f` packet, keeping raw results, conservative 436 matched/15 uncomparable default variants and 192 reviewed strict expected failures separate.
- [x] Extend the harness beyond its initial TreeWalker and native tree cohorts.
- [x] Freeze 401 common WPT variants for browser-env, npm and Chrome; count provisional routes separately.
- [ ] Complete host validation for both adapters against pinned Chrome, including negative controls; keep unproven cases provisional or unsupported.
- [ ] Record uncovered WPT variants and reasons in Markdown and JSON; link both in a GitHub issue.
- [x] Retain and independently verify the five source-matched `1b6451543` runs, raw status pairing and strict classification, with all original rows and build/resource receipts.
- [x] Complete the full frozen/common selection at guarded source `1b6451543` for Rust browser-env, npm and pinned Chrome, both candidate modes; retain errors, timeouts, resources and current private receipts.
- [ ] Rerun the historical assertion-mutation sweep on the final guarded source; do not treat prior escape counts as current validation.
- [ ] Compare every failure with pinned Chrome and commit static JSON oracle results.
- [ ] Independently review and validate the explicit spec-versus-Chrome switch for all registered decisions, both adapters, concurrent instances, actual nested/replaced frame inheritance and startup snapshots; keep spec and Chrome run reports distinct. See [DOM-CONFORMANCE-MODES.md](DOM-CONFORMANCE-MODES.md).
- [ ] Document every intentional Chrome-over-standard deviation in code and docs with evidence.
- [ ] Fix all Rust DOM gaps found by the battery.
- [x] Verify raw npm and Rust Chrome-mode matching at `1b6451543` on the measured Node26/macOS native host; this does not certify all adapters.
- [ ] Resolve remaining uncomparable/provisional host scope and validate other backends/platforms; keep deferred DOM scope explicit.

## Release candidate checklist

Final checks must bind the actual release source and package bytes. Earlier consumer builds and the accepted d4-source performance study are retained separately; they do not validate later canvas/touch changes. Preserve existing consumer work.

- [ ] Finalize crate READMEs, current guides, changelogs and release notes after the remaining source fixes; retain this scoped 0.8.11 refresh.
- [x] Retire superseded Markdown release, planning and interim conformance notes; preserve exact archived bytes and essential live proof. Use the [evidence index](DOM-CONFORMANCE-EVIDENCE.md), not old interim instructions.
- [ ] Run applicable local CI and release validation gates on the final source, including complete Promise/collection artifact admission; partial local checks and the earlier five-run source do not complete this step.
- [ ] Validate turbo-surf against the local v0.8.11 build in the later child chat; preserve existing Surf work.
- [ ] Validate turbo-test against the local v0.8.11 build.
- [ ] Validate turbo-html2pdf against the local v0.8.11 build.
- [ ] Push the release branch only when the owner requests it; do not open a PR or start remote CI during current local preparation.

## Performance experiments

Wide sibling traversal now uses a guarded numeric cursor instead of repeatedly scanning a whole child list; TreeWalker and NodeIterator share the path. Live mutations, adoption and resets still require valid neighbor identities or the fallback scan. This bounded work change is not a final-candidate whole-suite speed claim.

An 80-sample paired consumer study of the earlier d4 candidate was accepted as a wash. It does not establish a speed change for this later source. The optional experiments below are separate unfinished work; the Text realm microbenchmark above does not complete them:

- [ ] Start the requested tightly scoped Astra 6.3 high-effort session if available.
- [ ] Research five core performance improvements and verify microbenchmarks.
- [ ] Compare the release candidate with five separately built experiments.
- [ ] Keep changes that save CPU or memory without a speed regression, or improve speed by at least 2%.

