# v0.8.8 private release preparation — 2026-12-02

Historical checkpoint, not the current release gate. Use [PUBLISHING.md](../../PUBLISHING.md)
for the current release process. The source hashes and results below are frozen.

The initial preparation below used `6d575412dc7f2789aa6d12b3d57a8617fb7630fb`.
The later accepted interceptor runtime is `dfce660f99b15de6c327c14154d2c872c46e1eba`.
Private branch `codex/088-release-prep` starts with metadata/guard commit
`0562c0d47c4952072f5d8b2cf75a1847d20ca0dc`. It is not merged into release.
No PR, tag, SDK upload or registry publication was made.

## Completed local preparation

The parser and four DOM-family versions, path requirements, lockfiles, README and
four generated WASM package manifests agree at 0.8.8. Independent V8 158.0.0,
tiny-skia 0.11.4 and rav1d 1.1.0 pins are unchanged. Strict CSS artifact admission
and its fixtures now require 0.8.8; the version guard rejects a stale admission
literal or error message. The rebuild initially exposed that stale 0.8.7 literal.
The oracle-contract guard now recognizes the actual reviewed collectors' exact
`values.chrome` and `args['--chrome']` argument shapes; source hash checks remain.

Real macOS arm64 parser/CSS N-API and nodejs/web parser/CSS WASM builds passed on
Rust 1.98.0. The native and Node WASM CSS host ABI checks passed. All four WASM
packages were assembled with matching 0.2.122 bindgen and reviewed wasm-opt117.
Generated V8/tiny-skia source checks passed; no engine SDK was rebuilt.

Normal pre-commit coverage/conformance passed: 1,373 npm tests, runtime lines and
functions 100%, branches 97.41% against unchanged 97.3%. Vitest 32/32, Jest 3/3,
and conformance 1,782 passed / zero failed / nine existing skips. Python script
checks passed 133/133. Version/tag consistency and selector-dual guards passed.

The [public API report](public-api-0.8.8.txt) compares v0.8.7 and the prepared
source with identical tools/features. It found additions, no changed/removed old
items in that matrix. Rustdoc extraction is not native execution or V8 ABI proof.
Direct V8 consumers still need the coherent 158 graph and callback migration.

Actual core/layout/raster/derivative `.crate` archives passed Cargo's built-in
verification without `--no-verify`. An isolated directory registry then supplied
those exact archive checksums to a version-only consumer with no path patches;
16 tests passed for stock SVG pixels, compact/filtered/sparse sources and bounded
region paint. Compressed sizes: core 880,860; layout 7,396,895; raster 644,908;
derivative 214,108 bytes, each below 10 MB. No package was published.
Browser-env was file-list inspected only; this is not extracted-consumer proof.

Npm dry-run inspection found 136 files, 17,373,499 compressed bytes and 41,655,085
unpacked bytes for the local Mac/WASM subset. This is not the final multi-platform
npm archive. The original local `preparation-0.8.8.json` receipt was not retained
in the repository; this historical note does not replace current release checks.
Raw local logs/artifacts remain in `/private/tmp/dom-088-release-evidence` and
`/private/tmp/dom-088-release-packages`; they are not checked-in binary payloads.

## Explicit release gates still open

Both native core experiments completed three ABBABAAB blocks each on the
user-approved frozen full UI cohort. The interceptor win was accepted and merged;
idle-scan removal was flat and discarded. Later npm bulk-descriptor/native-result
screens were flat and were not merged. See docs/PERFORMANCE.md. No experiment
remains a release prerequisite.

The local npm payload remains a Mac/WASM subset; the release workflow must build
and validate every other platform artifact. Eight pinned V8 SDK bundles now have
permanent release assets. The active V8 publication matrix must pass real native
package/extracted contracts and source comparison before registry upload. Final
product CI, unchanged coverage floors, full mutations and registry checks remain
mandatory; no source-only receipt is relabeled as platform acceptance.

Turbo-html2pdf validates accepted 6d575412 in its own fresh chat and will coordinate
its requested timings. Turbo-test owns the five-consumer acceptance; this prep
does not duplicate or relabel those runs. All coverage floors and publish blocks
remain unchanged. No readiness claim extends beyond the recorded local scope.
