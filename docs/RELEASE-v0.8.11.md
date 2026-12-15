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

Individual feature branches have local tests and pinned Chrome 158 controls. The
full DOM WPT battery, final release gates and consumer validation are still
pending. See [the WPT harness](../harness/dom-wpt/README.md) for admission and
provisional-result limits; do not infer whole-browser conformance from targeted
controls.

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
- [ ] Run relevant local tests and release checks.
- [ ] Merge feature branches into the local release branch.

- [x] Build an initial DOM WPT measurement harness.
- [x] Extend the harness beyond its initial TreeWalker and native tree cohorts.
- [x] Freeze 401 common WPT variants for browser-env, npm and Chrome; count provisional routes separately.
- [ ] Validate both host adapters against pinned Chrome, including negative controls; mark unproven cases provisional or unsupported.
- [ ] Record uncovered WPT variants and reasons in Markdown and JSON; link both in a GitHub issue.
- [ ] Complete a source-matched DOM battery against Rust and npm without timeouts. The [9a5 run](evidence/dom-conformance-v0.8.11/rerun-wpt-9a5b1cb47/README.md) recorded one timeout per engine; isolated retries are separate diagnostics.
- [ ] Compare every failure with pinned Chrome and commit static JSON oracle results.
- [ ] Prefer DOM conformance unless pinned Chrome disagrees; then match Chrome.
- [ ] Document every intentional Chrome-over-standard deviation in code and docs with evidence.
- [ ] Fix all Rust DOM gaps found by the battery.
- [ ] Fix practical npm DOM gaps after Rust; file deferred npm gaps under v0.9.0.

## Release candidate checklist

Run after the ticket work is complete. Consumer checks and performance work are deferred to a later agent, without filing tracking issues for those four tasks.

- [ ] Update all crate READMEs, docs, changelogs and release notes.
- [ ] Review and clean obsolete Markdown release, planning and conformance files.
- [ ] Run applicable local CI and release validation gates.
- [ ] Validate turbo-surf against the local v0.8.11 build in the later child chat; preserve existing Surf work.
- [ ] Validate turbo-test against the local v0.8.11 build.
- [ ] Validate turbo-html2pdf against the local v0.8.11 build.
- [ ] Push the release branch; do not open a PR.

## Performance experiments

After ticket work and release candidate preparation:

- [ ] Start the requested tightly scoped Astra 6.3 high-effort session if available.
- [ ] Research five core performance improvements and verify microbenchmarks.
- [ ] Compare the release candidate with five separately built experiments.
- [ ] Keep changes that save CPU or memory without a speed regression, or improve speed by at least 2%.
