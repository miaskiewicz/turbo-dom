# v0.8.11 release notes

Status: unreleased.

## Changes

- Fix npm `new DocumentFragment()` ownership (#665), screenshot viewport-height flex layout (#664), and `prefers-color-scheme` and `forced-colors` media evaluation (#660, #663).
- Resolve logical sizes and insets in the cascade and layout, including bounded variable and layer handling (#662).
- Correct Path2D copy branding and constructor coercion (#658); support WHATWG TextDecoder encodings and streaming without replacing a host codec (#659).
- Improve constructed event and Window specimen parity (#648), including MessageEvent Window and MessagePort source conversion. Genuine ServiceWorker sources remain unsupported.
- Improve observer margins, counter descriptor handling, CanvasImageSource branding and bounded CanvasPattern replay (#656). Host pixels and unsupported raster cases remain explicit limitations.
- Add bounded transformed fixed-owner layout profiles for block, flex and grid cases (#661). The no-generated-content entry points require host proof and snapshot invalidation on live changes.
- Expose bounded native layer, frame and visibility evidence (#640). Host-fed evidence is not a complete browser frame census, clip chain, occlusion result or paint-order guarantee.
- Improve bounded SVG geometry, animated lengths and SMIL sampling (#650). Unsupported geometry and timeline cases do not imply general SVG parity.
- Add a DOM WPT measurement harness and targeted Rust, npm and browser-env fixes. Some routes are provisional or unsupported; the full battery and final release gates remain pending.

## Deferred to v0.9.0

- [#667](https://github.com/miaskiewicz/turbo-dom/issues/667): remaining SVG geometry, animation and host integration.
- [#668](https://github.com/miaskiewicz/turbo-dom/issues/668) and [#674](https://github.com/miaskiewicz/turbo-dom/issues/674): complex transforms and general flex, grid and auto-height fixed-owner layout.
- [#669](https://github.com/miaskiewicz/turbo-dom/issues/669): remaining bounded counter-style math.
- [#670](https://github.com/miaskiewicz/turbo-dom/issues/670): complete frame-aware layer and visibility evidence.
- [#671](https://github.com/miaskiewicz/turbo-dom/issues/671): npm DOMTokenList validation, indexed properties and realm parity.
- [#672](https://github.com/miaskiewicz/turbo-dom/issues/672) and [#673](https://github.com/miaskiewicz/turbo-dom/issues/673): remaining CanvasPattern raster sampling and real CanvasImageSource providers.
- [#681](https://github.com/miaskiewicz/turbo-dom/issues/681): radio indeterminate state during adoption.
- [#682](https://github.com/miaskiewicz/turbo-dom/issues/682): inherited collection indexed writes requiring a supported receiver seam.

## Rust source compatibility

`SnapshotError` adds `VariableComputation` for bounded CSS variable computation failures. Rust callers with exhaustive matches on this enum must add an arm. Static layout APIs report the failure through diagnostics.

## Validation

This checklist reflects local release source `a5cbb02db`. Reviewed fixes and
bounded host guards are merged. The latest full measurement below belongs to
older source `f5f396777`; it is not a measurement of this candidate. Adapter
fidelity, remaining npm matching, final source-matched runs in both modes and
release gates remain pending. See [the WPT harness](../harness/dom-wpt/README.md)
for admission and provisional-result limits.

### Latest exact 401-variant baseline

The latest verified full measurement is the [frozen `f5f396777` archive](evidence/dom-conformance-v0.8.11/full-mode-candidates-f5f396777/README.md).
All four candidate runs and the fresh Chrome oracle share that source and plan,
WPT `e4262470e942d456c363f674c6b5eec749845aca`, and selection SHA-256
`2a3bf3127e6f7b9f613343575af7e1a3c84dcf49a84ec6f905dbd7c4712722c3`.

| Run | Complete / unsupported | Named WPT pass / fail |
| --- | ---: | ---: |
| Chrome 158.0.8127.88 | 401 / 0 | 46,729 / 319 |
| Rust browser-env chrome-158 | 401 / 0 | 46,729 / 319 |
| npm chrome-158 | 387 / 14 | 46,510 / 452 |
| Rust browser-env spec | 401 / 0 | 46,840 / 208 |
| npm spec | 387 / 14 | 46,605 / 357 |

No candidate variant timed out or had a harness error. Raw Chrome-mode named
statuses match on all 401 Rust variants. npm matches on 337, differs on 50, and
leaves 14 unsupported. npm has 46,817 matching and 145 differing named status
pairs; Rust has 47,048 matching pairs. Matching failing statuses do not prove
equal behavior. The 14 npm Observable variants used the stock runtime without
the optional host; missing variants are not passes.

Many results remain provisional: the qualified comparison retains 43,641 Rust
and 43,779 npm observations under host models, with 15 uncomparable variants per
adapter. The source/build archive records controlled local incremental builds,
not independent or fully hermetic attestation. Raw agreement and strict spec
pass counts do not certify the 401 adapters or full DOM conformance.

Since f5, [TreeWalker traversal](evidence/dom-conformance-v0.8.11/npm-treewalker-traversal/README.md),
[token attribute interfaces](evidence/dom-conformance-v0.8.11/npm-token-attributes/README.md),
and [token-list coverage work](evidence/dom-conformance-v0.8.11/tokenlist-node-realm-array-v2/README.md)
have changed npm behavior. [Classic assertion delivery](evidence/dom-conformance-v0.8.11/native-classic-assertion-guard/README.md)
and [Range load/query guards](evidence/dom-conformance-v0.8.11/native-range-load-guard/README.md)
have tightened host evidence. These bounded checks leave outcomes provisional.
There is no fresh full count for the current source; do not carry the f5 totals
forward as current results.

The [versioned Chrome profile API](DOM-CONFORMANCE-MODES.md) defaults to
`domConformance: 'chrome'` with `chromeVersion: 'latest'`, meaning the latest
supported profile in this build: major 158, pinned to 158.0.8127.88. It does not
query the network or inspect an installed browser. The registry now has 25
mode decisions; these cover recorded differences, not whole-browser parity.
Local profile controls are retained in the [profile proof](evidence/dom-conformance-v0.8.11/versioned-chrome-profiles/README.md).
Other platform behavior remains unverified. Observable remains explicit opt-in;
its optional species-free host has local Mac evidence, while foreign ABI builds,
execution and the complete distribution inventory remain unverified. The f5
stock runs do not validate that opt-in path.

### Reviewed local merges

| Group | Merged scope | Retained checks and limits |
| --- | --- | --- |
| Signals | Abort algorithms before events; private/native reasons and dependent state; timeout coercion; Request reason bridge; idle-composite GC | [Conversion checks](../test/abort-any-conversion.test.mjs), [host interop](../test/abort-host-interop.test.mjs) and [GC controls](../test/abort-gc.test.mjs). These do not close host validation. |
| Moves and form owners | State-preserving `moveBefore`, disconnected moves, and option/label/form owner fixes | [Move regressions](../test/move-before.test.mjs). Historical failing move reports stay historical; final battery matching is pending. |
| OpaqueRange | npm control interfaces, private brands, value offsets, edit/lifecycle tracking and disconnected geometry | [Exact bounded controls](../harness/dom-wpt/oracles/opaque-npm-chrome158.md). Active connected geometry, highlights, hit-testing and user interaction remain unsupported. |
| Text realms | Genuine local constructor/prototype identity and private creation origin across factories, adoption, clone/import and shadow/template paths | [Reviewed source, controls and costs](evidence/dom-conformance-v0.8.11/npm-text-realm/README.md). Node, CharacterData, other interface families, method functions and host builtins still share broader realm state. |
| Document and FormData | Real anchor interface, bounded form-entry order/ownership, private trusted `formdata` events and construction reentry guard | [FormData proof and limits](evidence/dom-conformance-v0.8.11/npm-document-formdata/README.md). Full form serialization and remaining QName cases are not complete; the createDocument host marker stays provisional. |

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
- [ ] Rerun the full frozen/common selection on the final source for Rust browser-env, npm and pinned Chrome; retain resource hashes, build claims, errors and timeout data. Run both spec and Chrome modes on the final matching source/builds; the f5 baseline predates the latest TreeWalker/token fixes and host guards.
- [ ] Compare every failure with pinned Chrome and commit static JSON oracle results.
- [ ] Independently review and validate the explicit spec-versus-Chrome switch for all 25 registered decisions, both adapters, concurrent instances, actual nested/replaced frame inheritance and startup snapshots; keep spec and Chrome run reports distinct. See [DOM-CONFORMANCE-MODES.md](DOM-CONFORMANCE-MODES.md).
- [ ] Document every intentional Chrome-over-standard deviation in code and docs with evidence.
- [ ] Fix all Rust DOM gaps found by the battery.
- [ ] Close remaining practical npm mismatches and verify npm matching in the fresh full run; keep deferred DOM scope explicit.

## Release candidate checklist

Run after the DOM work and final measurement are complete. Surf, Test, HTML2PDF and performance work remain deferred to later agents. Preserve existing consumer work; do not create tracking tickets for these four tasks.

- [ ] Update all crate READMEs, docs, changelogs and release notes.
- [ ] Review and clean obsolete Markdown release, planning and conformance files.
- [ ] Run applicable local CI and release validation gates.
- [ ] Validate turbo-surf against the local v0.8.11 build in the later child chat; preserve existing Surf work.
- [ ] Validate turbo-test against the local v0.8.11 build.
- [ ] Validate turbo-html2pdf against the local v0.8.11 build.
- [ ] Push the release branch; do not open a PR.

## Performance experiments

Deferred to a later agent after DOM work and release candidate preparation. The Text realm microbenchmark above does not complete this phase. Do not create a tracking ticket for this deferred work:

- [ ] Start the requested tightly scoped Astra 6.3 high-effort session if available.
- [ ] Research five core performance improvements and verify microbenchmarks.
- [ ] Compare the release candidate with five separately built experiments.
- [ ] Keep changes that save CPU or memory without a speed regression, or improve speed by at least 2%.

