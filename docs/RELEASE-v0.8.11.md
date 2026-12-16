# v0.8.11 release notes

Status: unreleased. Final combined-source WPT counts, platform/artifact gates
and consumer validation are pending. Current work is local only: no PR, remote
CI, tag or publication is authorized by this document.

## Changes

- Fix npm `new DocumentFragment()` ownership (#665), screenshot viewport-height flex layout (#664), and `prefers-color-scheme` and `forced-colors` media evaluation (#660, #663).
- Resolve logical sizes and insets in the cascade and layout, including bounded variable and layer handling (#662).
- Correct Path2D copy branding and constructor coercion (#658); support WHATWG TextDecoder encodings and streaming without replacing a host codec (#659).
- Improve constructed event and Window specimen parity (#648), including MessageEvent Window and MessagePort source conversion. Genuine ServiceWorker sources remain unsupported.
- Improve observer margins, counter descriptor handling, CanvasImageSource branding and bounded CanvasPattern replay (#656). Host pixels and unsupported raster cases remain explicit limitations.
- Add bounded transformed fixed-owner layout profiles for block, flex and grid cases (#661). The no-generated-content entry points require host proof and snapshot invalidation on live changes.
- Expose bounded native layer, frame and visibility evidence (#640). Host-fed evidence is not a complete browser frame census, clip chain, occlusion result or paint-order guarantee.
- Improve bounded SVG geometry, animated lengths and SMIL sampling (#650). Unsupported geometry and timeline cases do not imply general SVG parity.
- Add per-document/current-standard versus recorded-Chrome DOM policy, genuine npm token-list and legacy/table interfaces, private tree/attribute backing, and targeted clone/import, namespace, traversal, selector, listener and collection fixes.
- Add a qualified optional native HTMLCollection bridge selected by `collectionBackend: 'auto'` only with its admitted Node/macOS payload and built-in native parser. Other paths retain JS; NodeList and NamedNodeMap are unchanged by this bridge. Observable auto-activates only for ordinary Windows with an actual native parser and a genuine supported host.
- Expand source-bound WPT measurement, real-realm routes and private assertion/registration guards. Exact standards-versus-WPT conflicts are classified without rewriting original assertions or raw statuses. Final combined-source battery and release gates remain pending.

## Deferred to v0.9.0

- [#667](https://github.com/miaskiewicz/turbo-dom/issues/667): remaining SVG geometry, animation and host integration.
- [#668](https://github.com/miaskiewicz/turbo-dom/issues/668) and [#674](https://github.com/miaskiewicz/turbo-dom/issues/674): complex transforms and general flex, grid and auto-height fixed-owner layout.
- [#669](https://github.com/miaskiewicz/turbo-dom/issues/669): remaining bounded counter-style math.
- [#670](https://github.com/miaskiewicz/turbo-dom/issues/670): complete frame-aware layer and visibility evidence.
- [#671](https://github.com/miaskiewicz/turbo-dom/issues/671): remaining npm token-list/Web IDL and realm scope beyond the targeted interfaces and same-realm routes delivered here.
- [#672](https://github.com/miaskiewicz/turbo-dom/issues/672) and [#673](https://github.com/miaskiewicz/turbo-dom/issues/673): remaining CanvasPattern raster sampling and real CanvasImageSource providers.
- [#681](https://github.com/miaskiewicz/turbo-dom/issues/681): radio indeterminate state during adoption.
- [#682](https://github.com/miaskiewicz/turbo-dom/issues/682): remaining fallback collection platform-object semantics and wider runtime/platform scope; the qualified native HTMLCollection bridge does not complete this issue.

## Rust source compatibility

`SnapshotError` adds `VariableComputation` for bounded CSS variable computation failures. Rust callers with exhaustive matches on this enum must add an arm. Static layout APIs report the failure through diagnostics.

## Validation

These notes summarize reviewed source changes and retained checks. There is no
final combined-source candidate score yet. Host fidelity, remaining npm work,
source-matched full runs in both modes, platform/package gates and consumer
checks remain open. See [the harness](../harness/dom-wpt/README.md) and its
[assertion-proof scope](../harness/dom-wpt/NATIVE-ASSERTION-DELIVERY.md).

### Historical full runs; final counts pending

The latest retained full baseline is the [frozen `bc12ae6ec` archive](evidence/dom-conformance-v0.8.11/full-mode-bc12ae6ec/README.md).
It contains fresh Chrome 158 and four candidate runs at that source, using WPT
`e4262470e942d456c363f674c6b5eec749845aca` and selection SHA-256
`2a3bf3127e6f7b9f613343575af7e1a3c84dcf49a84ec6f905dbd7c4712722c3`.
The earlier [f5 archive](evidence/dom-conformance-v0.8.11/full-mode-candidates-f5f396777/README.md)
and all their original reports remain unchanged. They are historical snapshots,
not measurements of the current candidate.

| Final candidate run | Status |
| --- | --- |
| Pinned Chrome oracle | Pending source-matched final run |
| Rust browser-env, Chrome and spec | Pending source-matched final runs |
| npm, Chrome and spec | Pending source-matched final runs |

Later fixes and stronger host guards change both behavior and evidence admission.
Old reports without current private assertion/registration receipts cannot be
upgraded by copying metadata into them. Their raw observed numeric statuses
remain intact even when current scoring leaves observations unverified.
Matching failing statuses do not prove equal behavior. Provisional and unsupported
routes remain separate; missing optional Observable variants are not passes.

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
Local profile controls are retained in the [profile proof](evidence/dom-conformance-v0.8.11/versioned-chrome-profiles/README.md).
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
| Moves and form owners | State-preserving `moveBefore`, disconnected moves, and option/label/form owner fixes | [Move regressions](../test/move-before.test.mjs). Historical failing move reports stay historical; final battery matching is pending. |
| OpaqueRange | npm control interfaces, private brands, value offsets, edit/lifecycle tracking and disconnected geometry | [Exact bounded controls](../harness/dom-wpt/oracles/opaque-npm-chrome158.md). Active connected geometry, highlights, hit-testing and user interaction remain unsupported. |
| Text realms | Genuine local constructor/prototype identity and private creation origin across factories, adoption, clone/import and shadow/template paths | [Reviewed source, controls and costs](evidence/dom-conformance-v0.8.11/npm-text-realm/README.md). Node, CharacterData, other interface families, method functions and host builtins still share broader realm state. |
| Document and FormData | Real anchor interface, bounded form-entry order/ownership, private trusted `formdata` events and construction reentry guard | [FormData proof and limits](evidence/dom-conformance-v0.8.11/npm-document-formdata/README.md). Later [strict document](evidence/dom-conformance-v0.8.11/npm-strict-document/README.md) and [XML clone base](evidence/dom-conformance-v0.8.11/npm-xml-baseline/README.md) checks remain bounded. |
| Private backing and interfaces | Private npm tree/attribute state, genuine legacy/token/table types, namespace-aware clone/import and constructor guards | [Backing proof and retained cost](evidence/dom-conformance-v0.8.11/npm-private-tree-v15/README.md), [legacy clone proof](evidence/dom-conformance-v0.8.11/npm-legacy-clone/README.md) and [token interfaces](evidence/dom-conformance-v0.8.11/npm-token-attributes/README.md). These do not establish complete Window realm isolation. |
| Collections and exact Node realm routes | Qualified native HTMLCollection platform objects and original fixed-fixture execution in the genuine Node realm | [Native collection scope](evidence/dom-conformance-v0.8.11/npm-native-collections/README.md), [exact XML host](evidence/dom-conformance-v0.8.11/npm-xml-node-main/README.md) and [Node routes](evidence/dom-conformance-v0.8.11/npm-nodes-more/README.md). Matching payloads and private proofs are required; split Window and fallback limits remain explicit. |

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
- [x] Extend the harness beyond its initial TreeWalker and native tree cohorts.
- [x] Freeze 401 common WPT variants for browser-env, npm and Chrome; count provisional routes separately.
- [ ] Complete host validation for both adapters against pinned Chrome, including negative controls; keep unproven cases provisional or unsupported.
- [ ] Record uncovered WPT variants and reasons in Markdown and JSON; link both in a GitHub issue.
- [ ] Rerun the full frozen/common selection on the final source for Rust browser-env, npm and pinned Chrome; retain resource hashes, build claims, errors and timeout data. Run both spec and Chrome modes on the final matching source/builds; historical baselines predate the latest fixes and private host guards.
- [ ] Compare every failure with pinned Chrome and commit static JSON oracle results.
- [ ] Independently review and validate the explicit spec-versus-Chrome switch for all registered decisions, both adapters, concurrent instances, actual nested/replaced frame inheritance and startup snapshots; keep spec and Chrome run reports distinct. See [DOM-CONFORMANCE-MODES.md](DOM-CONFORMANCE-MODES.md).
- [ ] Document every intentional Chrome-over-standard deviation in code and docs with evidence.
- [ ] Fix all Rust DOM gaps found by the battery.
- [ ] Close remaining practical npm mismatches and verify npm matching in the fresh full run; keep deferred DOM scope explicit.

## Release candidate checklist

Run after the DOM work and final measurement are complete. Surf, Test, HTML2PDF and performance work remain deferred to later agents. Preserve existing consumer work; do not create tracking tickets for these four tasks.

- [ ] Finalize crate READMEs, current guides, changelogs and release notes after the remaining source fixes; retain this scoped 0.8.11 refresh.
- [ ] Review and clean obsolete Markdown release, planning and conformance files.
- [ ] Run applicable local CI and release validation gates.
- [ ] Validate turbo-surf against the local v0.8.11 build in the later child chat; preserve existing Surf work.
- [ ] Validate turbo-test against the local v0.8.11 build.
- [ ] Validate turbo-html2pdf against the local v0.8.11 build.
- [ ] Push the release branch only when the owner requests it; do not open a PR or start remote CI during current local preparation.

## Performance experiments

Deferred to a later agent after DOM work and release candidate preparation. The Text realm microbenchmark above does not complete this phase. Do not create a tracking ticket for this deferred work:

- [ ] Start the requested tightly scoped Astra 6.3 high-effort session if available.
- [ ] Research five core performance improvements and verify microbenchmarks.
- [ ] Compare the release candidate with five separately built experiments.
- [ ] Keep changes that save CPU or memory without a speed regression, or improve speed by at least 2%.

