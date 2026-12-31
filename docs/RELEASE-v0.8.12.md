# v0.8.12 release checklist

Local branch: `codex/release-0.8.12`, based on latest fetched `origin/main` at `c64645c5b9c167266a4249f6fc79e1edf68c239b`.

The user authorizes pushing tested, locally merged batches to the remote release branch as work proceeds. No release PR, tag, manual remote CI dispatch or publication is authorized for this round. Do not change the V8 fork. Each issue needs a current-source reproduction, a complete acceptance review, a fix, meaningful regression tests and local checks before completion.

## Release preparation

- [x] Fetch origin/main and create local release branch.
- [x] Snapshot all 29 open issues and their comments.
- [x] Read and save issue comments; classify fork dependencies.
- [x] Assign26 eligible issues to GitHub v0.8.12; defer #613/#682/#680 after supported-SDK review. The later #682 no-fork experiment below was tested and rejected before returning it to v0.9.0.
- [x] Batch 1: #687 editability, #688 focus reentry, PR #692 with two adversarial rounds.
- [x] Batch 2: #685 ISO escape recovery, #690 npm decoder profiles and input conversion.
- [x] Batch 3: #684 private named child Windows, #694 captured CSS String reads.
- [x] Batch 4: #681 input adoption, related npm checkbox WPT fixes; #680 SDK deferral.
- [x] Batch 5: #686 Selection caret bounds, #689 npm range decimal spelling.
- [x] Batch 6: #677 exact bounded PI order, #678 escaped parser cost, #679 large exact UTF-16.
- [ ] Subsequent batches: 2–3 issues per local branch; test then merge locally into codex/release-0.8.12.
- [ ] Bump every DOM/npm/parser release version to 0.8.12; retain independently versioned forks.
- [ ] Prepare changelog and release-note stubs.
- [x] Review PR #692 round 1: correctness, selector semantics, coercion and lifecycle.
- [x] Fix and verify round-1 findings.
- [x] Review corrected PR #692 round 2: hostile inputs, realms, snapshots, bounds and performance.
- [x] Fix and verify round-2 findings.
- [x] Merge reviewed PR #692 locally into codex/release-0.8.12.
- [ ] Complete all no-fork issue fixes and regression checks.
- [ ] After all eligible GitHub issues are complete, audit shipped versus full DOM WPT coverage and add at least 200 distinct additional upstream DOM cases supported by both Rust and npm.
- [ ] Run those same added cases in separate Chrome and strict modes; preserve exact source pins, assertion delivery, expected failures, unexpected failures and XPASS checks. Do not double-count adapters/modes or HTML/CSS/Encoding cases as new DOM cases.
- [ ] Update all relevant crate docs and final release notes.
- [ ] Run relevant local release gates; record exact source/results.

## Issue scope

For every behavior change, review upstream WPT coverage. Add relevant WPT sources and their resource pins to the reusable harness with reviewed Rust browser-env and npm adapters. Preserve separate Chrome and strict DOM modes. Report expected failures, unexpected failures and unexpected passes independently in both modes. Do not count unsupported adapters or incomplete files as passes, and do not change strict expectations to encode a Chrome quirk.

| Issue | Work | Status |
|---|---|---|
| [#290](https://github.com/miaskiewicz/turbo-dom/issues/290) | browser-env XML: quadratic entity expansion is stopped with 'Entity too big' where Chrome builds the document | Tested retained-limit decision, merged/pushed in batch7; closed |
| [#613](https://github.com/miaskiewicz/turbo-dom/issues/613) | feat(v8): expose typed-array Fast API argument type (FastApiTypedArray / typed-array CType) | Rescoped issue: review no-fork helper/docs separately from fork-level tests; leave fork-required part in v0.9.0 |
| [#614](https://github.com/miaskiewicz/turbo-dom/issues/614) | perf(browser-env): add fast-call getters (nodeType, childElementCount, classList.contains, numeric computed style) | Fixed/merged/pushed batch8; closed:contains only; snapshots/modes/WPT/100%changed coverage and18–32%matched-debug microbench latency cuts |
| [#615](https://github.com/miaskiewicz/turbo-dom/issues/615) | feat: fast-call-friendly no-alloc accessors (buffer/scalar) for hot geometry/pointer/text reads | Needs current-source reproduction and full acceptance review |
| [#667](https://github.com/miaskiewicz/turbo-dom/issues/667) | SVG geometry and animation parity beyond v0.8.11 | Needs current-source reproduction and full acceptance review |
| [#668](https://github.com/miaskiewicz/turbo-dom/issues/668) | Fixed containing blocks: vertical writing, 3D and mixed transforms | Tested vertical/sideways slice plus bounded common-clip hit repair; hit117units,165/165changedlines34/34mappedarms, strictClippy;132mixed shapes explicitlyunsupported, wider3D/host scope staysopen |
| [#669](https://github.com/miaskiewicz/turbo-dom/issues/669) | fix(cssom): complete bounded counter-style math evaluation | Fixed/merged/pushed batch8; closed:789 native rows/mode,100% changed unit coverage, retained bounds |
| [#670](https://github.com/miaskiewicz/turbo-dom/issues/670) | Complete browser-aligned frame-aware layer and visibility evidence | Needs current-source reproduction and full acceptance review |
| [#671](https://github.com/miaskiewicz/turbo-dom/issues/671) | npm DOMTokenList: complete token validation, indexed properties and realm parity | Fixed/merged/pushed and closed under user-approved qualified-native scope;211 indexed controls and42 original WPT reports verified across npm/Rust modes and Chrome; portable fallback limit retained |
| [#672](https://github.com/miaskiewicz/turbo-dom/issues/672) | fix(raster): complete CanvasPattern sampling and alpha parity | Needs current-source reproduction and full acceptance review |
| [#673](https://github.com/miaskiewicz/turbo-dom/issues/673) | fix(canvas): integrate real CanvasImageSource pixels and lifecycle | Needs current-source reproduction and full acceptance review |
| [#674](https://github.com/miaskiewicz/turbo-dom/issues/674) | Complete transformed fixed layout for general flex, grid and auto-height | Needs current-source reproduction and full acceptance review |
| [#676](https://github.com/miaskiewicz/turbo-dom/issues/676) | Triage and address npm DOM WPT parity gaps | Needs current-source reproduction and full acceptance review |
| [#677](https://github.com/miaskiewicz/turbo-dom/issues/677) | Complete extreme-input PI attribute ordering parity | Fixed and merged in batch 6; exact large orders, proven input-dependent bound, native/npm clone controls |
| [#678](https://github.com/miaskiewicz/turbo-dom/issues/678) | Reduce HTML PI sentinel fallback parse cost | Fixed and merged in batch 6; byte-identical ABBABAAB microbench, rare-case latency/RSS reduction; ordinary case near flat |
| [#679](https://github.com/miaskiewicz/turbo-dom/issues/679) | Preserve UTF-16 in large HTML PI inputs | Fixed and merged in batch 6; exact typed bridge through8Mi UTF-16 units, fail-closed beyond limit, Rust/npm/WASM/combined controls |
| [#680](https://github.com/miaskiewicz/turbo-dom/issues/680) | Stop checkable activation on native listener termination | Deferred to v0.9.0: supported SDK cannot observe the pending termination at this boundary; regression retained |
| [#681](https://github.com/miaskiewicz/turbo-dom/issues/681) | Preserve radio indeterminate state across document adoption | Fixed locally in batch 4; native normal/snapshot adoption and related Rust/npm WPT pass |
| [#682](https://github.com/miaskiewicz/turbo-dom/issues/682) | Rust: preserve inherited indexed writes on live collections | Current-native-SDK blocker; tested delegation fixes72 inherited mismatches but introduces18 regressions; failed patch unmerged, issue open on v0.9.0 with exact evidence |
| [#683](https://github.com/miaskiewicz/turbo-dom/issues/683) | npm: reconcile AbortSignal Web IDL prototype with native Node Request | User chose keep Node support; defer OPEN to v0.9.0, explicit ancestry failure retained; no fork requirement claimed |
| [#684](https://github.com/miaskiewicz/turbo-dom/issues/684) | browser-env: named iframe WindowProxy lookup returns undefined | Fixed locally in batch 3; native lifecycle/GC/ownership controls and related WPT verified; npm CSSOM limits remain explicit |
| [#685](https://github.com/miaskiewicz/turbo-dom/issues/685) | TextDecoder: fatal ISO-2022-JP split escape errors poison later decode calls | Fixed locally in batch 2, with native/npm Chrome and strict controls; merged and closed after release integration |
| [#686](https://github.com/miaskiewicz/turbo-dom/issues/686) | Selection.toString: paragraph followed by BR emits an extra newline | Fixed locally in batch 5; 87 Chrome boundary cases and scoped native/WPT controls pass |
| [#687](https://github.com/miaskiewicz/turbo-dom/issues/687) | isContentEditable caches stale inherited state after contenteditable changes | Fixed locally in batch 1, including Chrome/strict boundary tests; merged and closed after release integration |
| [#688](https://github.com/miaskiewicz/turbo-dom/issues/688) | Focus reentry in blur handlers diverges from Chrome in browser-env and npm | Fixed locally in batch 1, including Chrome/strict boundary tests; merged and closed after release integration |
| [#689](https://github.com/miaskiewicz/turbo-dom/issues/689) | Match Chrome range value decimal serialization for step=any and large magnitudes | Fixed locally in batch 5; Chrome/strict behavior, 41 fresh controls and formatter100% unit line/branch coverage |
| [#690](https://github.com/miaskiewicz/turbo-dom/issues/690) | npm TextDecoder fatal streaming recovery and profile parity | Fixed locally in batch 2, with native/npm Chrome and strict controls; merged and closed after release integration |

| [#694](https://github.com/miaskiewicz/turbo-dom/issues/694) | fix(browser-env): CSS media condition export calls page-replaced String | Fixed locally in batch 3; native public reads/private export ignore guest String; original npm CSSConditionRule WPT remains unsupported |

| [#693](https://github.com/miaskiewicz/turbo-dom/issues/693) | fix(raster): transformed fixed descendants lose ancestor position on static screenshot path | Fixed/merged/pushed batch9:15Chrome pixel cases,2original WPTs through Rust/npm modes,100%changed unit coverage; actual Surf baseline9red/candidate18green through both screenshot APIs+realshim; closed after verified push |

| [#696](https://github.com/miaskiewicz/turbo-dom/issues/696) | Parse script-enabled live HTML roots with the correct noscript semantics | Live-root parser fix merged after current-source red/green tests, original WPT controls, strict Clippy and complete changed unit coverage; no consumer pin change |

## Review and validation record

PR #692 original head: `e17234235e1fc50f00b561ae03ca03a2a24b08d6`. Isolated review checkout: `/Users/grzegorz/.codex/worktrees/pr692-adversarial/turbo-dom`. Two adversarial rounds and fixes are complete; local merges61211ffd4/e50724cb3 include the reviewed code. See the batch1 review/evidence below.

Do not infer a full issue fix from bounded subset tests or historical v0.8.11 evidence. Host integration and current runtime regressions must be checked where the issue requires them.

## Batch 1 complete

Local feature branch: `codex/0812-batch1-focus-editing`, final commit `8176bf8da`.
PR #692 was merged locally with two adversarial review rounds and fixes; its
GitHub PR was not merged to main. The release branch includes the follow-up
focusout fix. Review and source-hashed WPT evidence are under
`docs/evidence/dom-conformance-v0.8.12/batch1/` and
`harness/dom-wpt/evidence/v0.8.12-batch1/final/`.

The final npm hook passed: 100% line/function coverage, 97.47% branch coverage,
zero failures (existing TODOs remain explicit). The two added HTML WPT sources
have 25 passing subtests in each of five runs: Chrome control, Rust/npm Chrome
and Rust/npm strict. These are not added to the DOM-only denominator.

An app startup cleanup retired the external review worktree. Its complete
startup snapshot `31138375d3a5414767ef9c7867489425038eff69` was recovered into
repository-owned `.worktrees/0812-batch1`, with matching compiled-source hashes.
The failed hook overlapped a recorded 1,002-second host sleep; its log is retained.
The unchanged hook passed under a process-scoped idle-sleep guard.

## Batch 2 complete

Feature commit: `144ef45b4` on `codex/0812-batch2-codecs`.
Local release merge: `f0e8d093d1cc5d208d39dcf4cc5c05547039dda0`.

#685 and #690 now share a streaming codec engine across native browser-env and
npm native/WASM bindings. Error recovery, all ISO escape partitions, BOM state,
input brands, detached/resizable/shared backing and independent profile facts
are covered. Host codecs and the V8 fork/SDK stay unchanged.

Validation: native24; core codec10; core profile3; Rust parser boundary1; npm13
per parser; strict Clippy/CC; full npm2775pass/0fail with7existing optional skips
and2existing TODOs. Full npm coverage100%lines/functions,97.48%branches. The new
npm module and Rust codec unit measurements report100%lines/mappedbranches;
other tool/category limits are stated in the evidence, not hidden as100%claims.

The additional Encoding WPT suite has4Window sources/57subtests. Native and both
npm parsers require57PASS in strict mode,53PASS+4exactXFAIL in Chrome mode. Pinned
Chrome independently matches those four failures. Worker META variants are not
counted as WPT passes. Encoding counts stay outside the DOM-only denominator.

See `docs/evidence/dom-conformance-v0.8.12/batch2/` and
`harness/dom-wpt/evidence/v0.8.12-batch2/final-inputs/`.

## Batch 3 complete

Feature commit: `e4ffbe8b67a7d81985626e652e1cf1c2ae380664`.
Local release merge: `1c75dd59bbfcef5bf15bcf69514618d4c2165089`.

#684 and #694 are fixed locally. Native Window naming now uses the genuine
private provider, live target names and full owner/serial/generation guards.
Weak references prevent removed iframe retention. Captured String protects
both public media-condition reads and genuine private stylesheet export.
Independent Chrome controls retain the native strict/Chrome duplicate-order
split. No V8 fork or SDK update was made.

Validation:23unique scoped native tests plus3core profile tests;42profile/registry
JS tests; strict browser all-target Clippy and repository complexity gates;
ordinary NAPI addon build; normal npm hook2775pass/0fail,7existing optional skips,
2existing TODOs,100%lines/functions and97.49%branches.

The additional5HTML/CSS WPT sources have11subtests. Rust strict, Rust Chrome and
pinned Chrome pass11. npm with native/WASM parsers in both profiles passes10
and records1unsupported original CSSConditionRule failure. No fake grouping
interface or modified assertion hides that existing npm CSSOM gap. These
counts stay outside the DOM-only inventory.

See `docs/evidence/dom-conformance-v0.8.12/batch3/` and
`harness/dom-wpt/evidence/v0.8.12-batch3/final/`.

Nine no-fork issue tickets are now fixed locally;17remain. #680 is open on
v0.9.0 after the supported-SDK boundary review. #676 also has five fewer npm
checkbox WPT gaps, but stays open. Next batch:#677 PI order, #678 sentinel fallback cost, #679 large UTF-16 PI parsing. Version bump, complete release documentation and
final release gates remain pending.
Historical batch status: no public issue closures, PR, push, tag or publication had been made at that point.

## Batch 4 complete

Feature commit: `b28cb2522934b1a8d070a8151c86f4e1aed18bb2`.
Local release merge: `14a6517fbded85987a11c577e346afe6b3432c58`.

#681 preserves private input indeterminate state on adoption. Thirty pinned
Chrome cases pass with both native profiles and normal/snapshot contexts.
Native activation11pass/1retainedSDKignore; input state2pass; npm state6pass;
strict Clippy and actual complexity gates pass. Four original input WPT
sources/16subtests pass on Rust and npm native/WASM in both profiles and
pinned Chrome. Counts stay outside the DOM-only denominator.

The normal npm commit gate passed2781tests,0fail,7existing optional skips and
2existingTODOs. A first gate caught stale source-line references after edits;
only exact marker lines were refreshed, with the failed log retained. #680
stays open on v0.9.0 with unchanged regression and documented SDK evidence.
No fork update, public issue closure, PR, push, tag or publication was made.

## Batch 5 complete

Feature commit: `ecb242f4970a42a1df03fd717a5b69bb2e0ca829`.
Local release merge: `58ebb4a2a8b46c094a13c8dd493e008ba3cb1241`.

#686 fixes final line-break caret bounds;87freshChrome cases and12scoped
native Selection tests pass, with one unchanged developer probe ignored.
#689 matches Chrome bounded decimal range spelling after exact grid decisions;
strict mode preserves valid in-range source spelling. New formatter unit
coverage:76/76lines,34/34branches,5/5functions.73range tests and12JSprofile
checks pass; strict Clippy, repository complexity and ordinary NAPI build pass.

Three original WPT sources add7subtests: npm native/WASM passes7in both modes;
Rust/pinnedChrome pass6and retain1exact tentative stringifier failure. No
unexpected failures/XPASS or DOM-only denominator inflation. Native full-HTML
fixture parsing fixes a diagnostic adapter error without touching assertions.
Normal npm commit gate:2786pass,0fail,7oldoptional skips,2oldTODOs;100%lines
andfunctions,97.49%branches. See batch5 source-hashed evidence.

Tested local merges are pushed to `codex/release-0.8.12` as authorized. No PR,
tag, manual CI dispatch or publication is made. The thirteen fully fixed issue tickets are now closed after release-branch integration, as the user authorized. Partial work and supported-SDK deferrals stay open.

## Issue closure policy

After a complete fix is tested, merged into the release branch and pushed,
close its GitHub issue with the source-specific evidence. No release PR is
authorized yet. The user approved this policy after the first five batches.

Closed: #687, #688, #685, #690, #684, #694, #681, #686, #689, #677, #678, #679 and #290.
Their comments link the exact batch proof and distinguish branch completion
from main integration or publication. #676 stays open for its remaining WPT
work; #680 stays open on v0.9.0 for the supported-SDK termination boundary.

## Batch 6 complete

Feature79920b8e88140c920c3c0feb38d5db060413370d was merged into release at
affcfc686edaf65fa441e1cf51fa5a433f62b6fd. #677/#678/#679 acceptance is in
`docs/evidence/dom-conformance-v0.8.12/batch6/README.md`. Changed-code unit
coverage is100% of measured Rust22lines/6mappedarms and JS50lines/34mapped
branches. Full normal npm hook passed2803tests,0failures,7existing optional
skips and2existingTODOs;100% lines/functions and97.50% branches.

Exact native/WASM/combined parser and original WPT controls pass. The rare
escaped parse path is84%–96% faster warm with68%–79% lower peak child RSS on
three20k-cell cases; the ordinary case is near flat. These are component
microbench results, not whole app/Vitest speedups. UTF-16 input has an explicit
8Mi-unit cap and rejects larger malformed sources atomically, without repair.
PI ordering uses the documented input-dependent bound, not the old fixed quota.

Fourteen eligible issue tickets remain after this batch. The separate200-case
DOM-only WPT expansion still follows completion of all eligible issue fixes.
No PR, tag or publication is made.

## Batch 7 complete

XML #290 retains the existing aggregate UTF-8 attribute/default budget, with
public boundary tests and a written policy. Four fresh controls match Chrome;
two deliberately retain the resource rejection. This is the issue's explicit
keep-and-document option. No Rust production parser code or limit changed.

Partial #671 fixes per-window token-list identity, module-private brand checks,
reset/adoption attribute aliasing and inherited numeric reads. Qualified native
interceptors match211pinned Chrome indexed controls. The original six token-list
WPT assertions pass on the real owned Node global in both npm parsers/profiles,
and both Rust profiles. The main guarded-battery route and portable reflection
gap remain open. No Proxy invariant workaround, global patch or new V8 fork.

Normal npm hook:2816pass,0fail,7oldoptional skips,2oldTODOs;100%lines/functions,
97.54%branches. Unit maps cover69/69changedJS lines and66/66mapped branches.
Two Rust XML units and strict core Clippy pass. Related internal-subset WPT
passes on all paths. These already-selected DOM/DOMParsing assertions do not
count toward the later200distinct additional DOM-only variants.

Thirteen eligible issues remain after #290 closed. No PR is authorized.

## Batch 8 complete

Counter math (#669) and the re-scoped token-list Fast API (#614) are merged at
`4953a1ab137ee19b7992902e5a512017e90d4364`. Source-specific receipts, complete WPT reports, changed unit
coverage and paired microbench data are in
[the batch8 evidence](evidence/dom-conformance-v0.8.12/batch8/README.md).
No V8 fork change or PR is made.

## Batch 9 vertical increment

The next tested increment admits a bounded definite vertical fixed-owner capture
and fixes sideways-lr box coordinates. It does not complete #668/#674. Independent
Chrome158 geometry/hit controls, three unchanged original WPT reftests, Rust/npm
strict/Chrome mode adapters and 179/179 changed unit lines plus 108/108 mapped
branch outcomes pass. See `docs/evidence/dom-conformance-v0.8.12/batch9-vertical-writing/`.
The WPT files are CSS tests and receive zero credit toward the later 200+ DOM
expansion. Actual Surf acceptance and broader projective/mixed/nested profiles
remain pending. No new issue is closed from this increment.

## Batch 10: qualified native token-list scope complete

The user selected exact parity on qualified native hosts for #671. Reviewed
qualification evidence was merged and pushed at
`66cd1a9c3ac1874d6f6e6097374e735234a99b1f`, then the GitHub scope was updated
without removing the original history. Issue #671 is closed after independent
remote-state verification. At that closure there were17 completed eligible issues and9 open; the subsequent #682 scope return below makes10 open.

All42 original six-file reports match independent pinned Chrome names, statuses,
resources and failure messages:1,608 passes and one shared raw MathML failure
per configuration, with the existing strict XFAIL retained. The final Rust
probe was built on source60573aa with exact SDK and source receipts; both npm
parsers used the actual qualified native collection backend. No timeout,
unsupported or XPASS was hidden. These already-shipped WPT sources add zero
credit to the later200+ distinct new DOM variant requirement. The safe portable
fallback and unqualified-host limitations remain explicit. Full proof is in
[issue671-qualified-native/README.md](evidence/dom-conformance-v0.8.12/issue671-qualified-native/README.md).

The user's fresh #680/#682 milestone question was checked against current
issues and the retained supported-SDK boundary evidence. #680 stays open on
v0.9.0: pending termination is not visible at the required callback boundary.
Fresh #682 review found a possible supported native-delegation route, so the
issue was moved back to v0.8.12 for bounded red/green investigation. The missing
receiver accessor alone does not establish a fork requirement. No fix is
claimed and no SDK rebuild was made. Original direct/inherited/Proxy writes,
brands, document.all, snapshots and shared WPT failures remain acceptance gates.
There are now27 release issues:17 closed and10 open; only #613 and #680 remain
in the fork-deferred milestone. See the [milestone decision](https://github.com/miaskiewicz/turbo-dom/issues/682#issuecomment-8192103042).

## #682 current-SDK experiment rejected

The requested recheck briefly returned #682 to v0.8.12 for an actual supported
native-delegation experiment. Fresh Chrome225-row controls and current-equivalent
Rust baseline were retained in both modes. Normal and snapshot native tests
proved the candidate fixes72 inherited cases but regresses18 previously passing
direct-write/boundary results per profile. No red production code was merged.

For the current native representation, preserving those results needs a supported
actual-receiver input alongside should-throw mode. The matching Rust/C/public V8
callback interface lacks it. Simple Proxy aliases also break document.all object
kind, and JS accessors do not preserve readonly data descriptors and Reflect.set
results. No safe complete current-API alternative was established. Under the
user's frozen-fork release rule, #682 returned OPEN to v0.9.0. This is a practical
SDK blocker, not a proof against every imaginable future architecture. The exact
failed design is retained at local checkpoint58ec89978 and in
[issue682-sdk-boundary/README.md](evidence/dom-conformance-v0.8.12/issue682-sdk-boundary/README.md).
The failed prototype earns no coverage pass, issue closure or new DOM WPT credit.
Current release scope is26 eligible issues:17 closed and9 open.

## #668 bounded joint-clip repair merged

The hit-query slice is merged at
`cc7b90ef6674a7fc0d5e9f0d1dd09bd2673f32b2`. All24 owned source/control inputs
match the actual validated508175ae4 source byte-for-byte. Seven new and110
retained native units pass; strict layout all-target Clippy and static guards
pass. Actual unit-only LLVM22 maps cover165/165 changed executable lines and
34/34 mapped source branch arms. Unmapped enum/terminal-comparison/Result
categories, their supplemental public controls, and structural guard proofs
are stated explicitly in the [exact proof](evidence/dom-conformance-v0.8.12/issue668-hit-query/README.md).
No threshold, source exclusion or MC/DC/IR proxy was used.

The repair intersects the common query region across owning overflow and proven
legacy rectangles, retaining float/layout-unit admission and a query-wide work
bound. It matches4,356 measured native/Chrome comparisons. The132 mixed-shape
comparisons remain explicitly unsupported. Four original WPT files pass24
Chrome assertions but remain unsupported on standalone npm/Rust document hosts
without genuine live geometry; no geometry stand-in or original-WPT pass is
invented. Those sources earn no later DOM expansion credit. Whole #668 remains
OPEN for the larger transform and qualified-consumer requirements.

## #683 user-approved compatibility deferral

Fresh independent Chrome/Node26 controls and original IDL attribution prove the
current ancestry/direct-host conflict. Native host interop12/12 passes and both
npm profiles retain the exact browser ancestry failure. The user chose
“Keep Node support; defer #683 open.” It stays OPEN on v0.9.0. No runtime source,
expectation or host global changed, and no new V8 fork is claimed necessary.
The [complete proof](evidence/dom-conformance-v0.8.12/issue683-host-boundary/README.md)
retains all raw IDL failures, host-version boundaries and excluded attempts.
The diagnostic/control commit's normal hook passed2,816 tests with zero failures,
seven existing skips and two TODOs. Current release scope is25 eligible issues:
17 closed,8 open. The later200+ distinct new DOM WPT expansion remains pending.

## #676 initial WPT triage and enumeration repair

The first64 original variants from the frozen401 selection have source-specific
fresh Chrome158 and npm native/WASM reports in both conformance modes. Packets
retain exact original names/resources, known shared browser failures, existing
profile differences and the default WASM Observable unsupported boundary. These
already-shipped variants do not count toward the later200+ DOM expansion.
Whole #676 and the remaining frozen selection stay open.

The [XML doctype repair](evidence/dom-conformance-v0.8.12/issue676-xml-doctype/README.md)
preserves private identifiers and explicitly separates strict-standard and
Chrome158 quote behavior. Changed unit coverage is32/32 lines and31/31 mapped
source arms. The [collection enumeration repair](evidence/dom-conformance-v0.8.12/issue676-own-key-enumeration/README.md)
now matches all27 raw Chrome controls on both collection hosts while preserving
strict fallback ordering. Its actual unit proof covers17/17 changed source
lines and21/21 mapped JavaScript/CJS arms. Native strict ordering and the
portable Chrome throwing-call limitation remain explicit unfixed boundaries;
no whole-backend parity claim follows from these bounded repairs.

## #696 live HTML scripting parser fixed

Live root, independent, staged, snapshot and srcdoc installs now explicitly parse
with scripting enabled. Existing inert parser entry points, DOMParser, XML and
plain core defaults keep their prior contracts. Original UTF-16 provenance,
processing instructions and source positions stay intact. No tree stripping or
blanket block on dynamically inserted noscript scripts is used.

The [source-specific proof](evidence/dom-conformance-v0.8.12/issue696/README.md)
retains the native red reproduction,15 passing unit tests,68 original html5lib
parser runs,10 original WPT tests in each native conformance mode and10 passing
independent Chrome158 tests. Strict core/browser-env all-target Clippy passed.
Actual selective unit coverage is98/98 changed mapped executable lines and6/6
mapped source branch arms. Unmapped constants, imports and delimiters are
listed; no MC/DC, whole-crate coverage or consumer publication claim is made.
The failed first test fixture and late Chrome observer attempt remain in the
packet. Both were corrected without changing original assertions.

Current release scope is26 eligible issues:18 completed and8 remaining. GitHub
closure follows verified release-branch push. The published consumer SDK and
pin remain unchanged. No v0.8.12 PR is open.

## PR695 static fit review

The reviewed contribution uses the same contextual text advances for static line-fit and max-content measurement. Two independent adversarial reviews led to an empty-line fast return and stronger retained-text, narrower-wrap, float/table, cursor and edge tests. The native HTML path stays unchanged. Actual new tests improve from baseline1pass/3fail to4pass. Related43unit/57integration/5historicalChrome156 tests and strict Layout/Raster-example lint pass;6freshChrome158 authored controls are retained. Changed production unit coverage is13/13mapped lines and4/4source arms.

The relevant unchanged original CSS WPT is captured through four genuine npm deliveries. Its ordinary min-content relation remains a known raw failure on both baseline and candidate (identical23538pixel difference); all four serialized-reference fidelity checks pass. The reusable strict diagnostic exits nonzero, retains full images/coordinates, and does not claim DOM expansion credit or close #674. See `docs/evidence/dom-conformance-v0.8.12/pr695-static-kerned-fit/`. No release PR/tag/publish is opened.

## #668 bounded target-query repair

Border-box target admission now uses the reviewed Chrome158 point-query area, while public strict `contains()` and ancestor/viewport logic stay unchanged. All123scoped units pass, including the50,000-node/nested budget regression. Complete new-helper/parent/square scope has85/85UNIT lines and20/20source arms; strict Layout all-target Clippy and complexity9 pass. All5,692target controls match with0newfalsehits;10oldclipfalsehits and unchangedviewport gaps stay explicit. Full#668 remains open. See `docs/evidence/dom-conformance-v0.8.12/issue668-target-query/`.

## #676 complete current-source WPT triage

The completed frozen401 ledger retains47048 original subtest identities and35 immutable five-lane packets. The current-source join replays61 earlier variants in four npm lanes and joins the already-current captures by exact runtime/binding bytes; it does not pretend all captures were made at one final Git HEAD. Native Chrome-profile outcomes match the independent Chrome158 outcomes, including319 shared raw failures. Strict mode retains192 raw failures explained by the pinned current standards/proposal review. Default WASM has14 unsupported Observable URLs and seven additional executed Chrome-profile collection failures; provisional XML/realm hosts keep their explicit limits.

The native strict collection own-key ordering gap remains open as [#697](https://github.com/miaskiewicz/turbo-dom/issues/697) in v0.9.0. The measured Proxy workaround was rejected for real callback and write regressions; the carrier route needs a matching runtime Receiver/delegation capability. No rejected product code is merged and no universal fork-only theorem is claimed. See the [complete triage disposition](evidence/dom-conformance-v0.8.12/issue676-triage-complete/DISPOSITION.md), [current-source join](evidence/dom-conformance-v0.8.12/issue676-current-source-join/README.md) and [normative classification](evidence/dom-conformance-v0.8.12/issue676-current-normative-review/README.md).

This completes19 of26 eligible release issues; seven remain: #615, #667, #668, #670, #672, #673 and #674. GitHub closure follows the verified release-branch push. Replaying these shipped original variants earns zero credit toward the later200+ distinct new DOM WPT expansion. No release PR, tag or publication is opened.

## #615 measured geometry buffer sibling

The new immutable-snapshot `metrics::element_geometry_into` writes into caller-owned Rect storage, returns a Copy summary and borrows errors. Existing geometry API behavior stays unchanged. All validation/capacity checks precede writes; no allocation, V8 handles, serde or lazy layout occurs. Six UNIT and two real first-call/positive-control allocation tests pass; changed handwritten UNIT coverage is136/136lines and26/26sourcearms. Strict all-target lint and complexity9 pass. See [the exact proof](evidence/dom-conformance-v0.8.12/issue615-buffered-geometry/README.md).

Actual fixture-scoped op measurement and source-matched Surf co-design precede the API. Current live wrapper/freshness/scroll/frame work remains host-owned; no end-to-end Fast or latency claim is made. Unobserved text reads do not gain speculative APIs. No new DOM WPT expansion credit follows.

## Real-execution WPT adapter + Rust-lane extension (final v0.8.12 slice)

v0.8.12 lands a real-execution WPT adapter on both npm and Rust lanes. `harness/dom-wpt/per-url-runner.mjs` runs every pinned `<slug>.selection.json` through `createEnvironment` (npm/native/{spec,chrome-158}) and `turbo-dom-browser-env`'s `parity_probe` example against V8 158 / Chrome 15.8.62.31 (rust/browser-env/{Spec,Chrome158}), plus a reader-only `chrome-158/vs-spec` analysis lane that compares the captured Chrome 158 oracle to strict DOM spec per subtest. The four execution lanes + the analysis lane are driven by `test/wpt-execute-batch-01.test.mjs`, which scans every selection with a slug and asserts observed status matches the recorded baseline. `harness/dom-wpt/REAL-COVERAGE.md` carries the running per-lane PASS/FAIL/UNSUPPORTED/TIMEOUT/HARNESS_ERROR counts and the Chrome self-non-conform breakdown; the pinned top-line across 290 URLs is: 57 URLs where Chrome 158 fully conforms to strict DOM, 45 Chrome-non-conforming (86 non-conforming subtests after fixing the string-vs-numeric counter bug). Local gates pass end-to-end: full `npm test` 4598/4598 (0 fails), `node --test test/wpt-execute-batch-01.test.mjs` 539/539, 4-crate clippy clean on pinned Rust 1.98.0, `cc-check --max 9` clean, oxlint `complexity` max 9 clean, `conformance` 100%, `check-versions` green at 0.8.12.

The adapter + Rust-lane extensions unlock named WPT subsystems on `rust/browser-env/*`: `<iframe srcdoc>` parses into contentDocument's own tree, `<iframe src="support/...">` subframe HTML loading, per-realm ES intrinsics on contentWindow (`cw.Function` / `cw.TypeError` / `cw.Proxy` / `cw.Error` / `cw.Array`), `window.frames[n]` + `window.length` indexed WindowProxy access, and parser-time MutationObserver dispatch. `dom-events-event-dispatch-single-activation-behavior` flips UNSUPPORTED→PASS 132/132 on all four real-exec lanes via rtdom form submit/reset boundary handling, `<details>` toggle path, hyperlink location.hash + HashChangeEvent dispatch, and npm-side `on<type>` inline event handler compilation (new `setInlineEventHandlerCompiler` export). `moveBefore` nonce clearing lands in `insert_prepared`. 5 batch-6 XML/XHTML/SVG URLs flip PASS on all 4 lanes via a new `createXmlEnvironment` entry in `src/runtime/index.mjs` and `parity_probe --wpt-xml` for the Rust path. Schema-fill extends 78 older-schema baselines with honest `rust/browser-env/*` rows (45 PASS + 91 FAIL + 88 UNSUPPORTED). Partial-subset gates on 7 observable-tentative URLs wire `subtests` + `failingSubtests` so runtime fixes refresh the subtest-name list in the same commit as the fix.

Deferred to v0.9.0: form-owner-after-move 24/28 fails blocked on html5ever parser-time form element pointer ([#701](https://github.com/miaskiewicz/turbo-dom/issues/701)); `replace_document_content` listener behavior investigation ([#700](https://github.com/miaskiewicz/turbo-dom/issues/700)) — the function's byte-identical code on v0.8.9/v0.8.11 plus its documented listener-preservation contract mean the reported turbo-surf repro is not a release regression but needs deeper diagnosis.
