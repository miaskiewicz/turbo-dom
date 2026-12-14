# v0.8.11 release notes

Status: unreleased.

## Changes

- Bind constructed DocumentFragments to their window document (#665).
- Resolve screenshot root heights against the viewport (#664).
- Evaluate screenshot color scheme and forced colors media queries (#660, #663).
- Fix Path2D copy brands and constructor conversion (#658).
- Add streaming TextDecoder support for WHATWG encodings and preserve host codecs (#659).
- Fix logical box properties (#662); improve observer margins and counter descriptors (#656).
- Add a scoped DOM conformance harness for npm, browser-env, and Rust core.
- Improve SVG geometry and dashed-stroke queries (#650). Remaining parity work is deferred to #667 for v0.9.0.

## Rust source compatibility

`SnapshotError` adds `VariableComputation` for bounded CSS variable computation failures. Rust callers with exhaustive matches on this enum must add an arm. Static layout APIs report the failure through diagnostics.

## Validation

Local npm test and coverage gate passed for release setup and #665.
Merged layout/raster style and screenshot suites passed (21 + 7 + 31 tests).
The Path2D Chrome parity test passed with the patched V8 SDK. Full release checks remain pending.

## Work checklist

- [x] Branch from latest origin/main and update release versions.
- [x] Create release notes and changelog stubs.
- [x] Fix #665: DocumentFragment ownerDocument.
- [x] Fix #664: viewport-height flex footer.
- [x] Fix #663: forced-colors media queries.
- [x] Fix #662: logical sizes and insets (turbo-dom controls pass; Surf consumer check remains in the release candidate checklist).
- [ ] Fix #661: general flex/grid and auto-height transformed fixed containing blocks. Vertical writing, 3D and mixed transforms are deferred to #668 for v0.9.0.
- [x] Fix #660: prefers-color-scheme media queries.
- [ ] Complete #656 and #640. #648, #658 and #659 are fixed; remaining #650 work is deferred to #667 for v0.9.0.
- [x] Download and verify the pinned Chrome 158.0.8127.88 oracle.
- [x] Use the pinned oracle for behavior controls.
- [ ] Run relevant local tests and release checks.
- [ ] Merge feature branches into the local release branch.

- [x] Build an initial DOM WPT measurement harness.
- [ ] Extend the harness beyond its initial TreeWalker and native tree cohorts.
- [ ] Reach about 450 common WPT variants runnable in browser-env, npm and Chrome; count provisional routes separately.
- [ ] Validate both host adapters against pinned Chrome, including negative controls; mark unproven cases provisional or unsupported.
- [ ] Record uncovered WPT variants and reasons in Markdown and JSON; link both in a GitHub issue.
- [ ] Run the completed DOM battery against Rust and npm.
- [ ] Compare every failure with pinned Chrome and commit static JSON oracle results.
- [ ] Prefer DOM conformance unless pinned Chrome disagrees; then match Chrome.
- [ ] Document every intentional Chrome-over-standard deviation in code and docs with evidence.
- [ ] Fix all Rust DOM gaps found by the battery.
- [ ] Fix practical npm DOM gaps after Rust; file deferred npm gaps under v0.9.0.

## Release candidate checklist

Run after the ticket work is complete:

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
