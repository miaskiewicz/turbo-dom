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

This checklist reflects local release source `0fca92545`. Reviewed targeted fixes
are merged, as listed below. Host validation, remaining npm matching, the explicit
spec-versus-Chrome switch, and a fresh full battery on the final candidate remain
pending. Final release gates and consumer validation are also pending. See
[the WPT harness](../harness/dom-wpt/README.md) for admission and provisional-result
limits. Targeted controls do not certify a whole browser host.

### Latest exact 401-variant baseline

The latest retained full run is the [frozen `6a146a0049` archive](evidence/dom-conformance-v0.8.11/rerun-wpt-6a146a0049/README.md),
not a run of `0fca92545`. It uses WPT `e4262470e942d456c363f674c6b5eec749845aca`
and the exact 401-variant selection SHA-256
`2a3bf3127e6f7b9f613343575af7e1a3c84dcf49a84ec6f905dbd7c4712722c3`.
Every valid engine completed all 401 variants and reported 47,048 subtests, with
zero timeouts, harness errors, unsupported or incomplete variants.

| Engine | Raw pass | Raw fail |
| --- | ---: | ---: |
| npm | 46,401 | 647 |
| Rust browser-env | 46,729 | 319 |
| Chrome 158.0.8127.88 | 46,729 | 319 |

These raw totals include adapted hosts. Browser-env's named statuses align on 401
variants; npm aligns on 306 and differs on 95. npm has 364 failures against
passing Chrome rows and 36 passes against failing Chrome rows. Equal failure
statuses do not establish equal behavior. Host fidelity and independent
source-to-binary provenance remain unproven. The later [PI signature update](evidence/dom-conformance-v0.8.11/xml-pi/README.md#current-wpt-signature-at-6a146a0049)
changes comparison coverage, not product behavior or WPT pass status. The
merged targeted checks below have separate scopes; the frozen totals stay
unchanged until a fresh full run.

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
- [ ] Rerun the full frozen/common selection on the final source for Rust browser-env, npm and pinned Chrome; retain resource hashes, build claims, errors and timeout data. The latest 401 baseline completed without timeouts but predates the merged groups above.
- [ ] Compare every failure with pinned Chrome and commit static JSON oracle results.
- [ ] Implement and validate the explicit spec-versus-Chrome behavior switch; the existing deviation registry is not a completed switch.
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

- [ ] Finish `domConformance` / `DomConformance` switch for every registered deviation; validate spec and pinned Chrome 158 modes, concurrent runtime isolation, snapshot contexts, and both adapters. First milestone and remaining cases: [DOM-CONFORMANCE-MODES.md](DOM-CONFORMANCE-MODES.md).
