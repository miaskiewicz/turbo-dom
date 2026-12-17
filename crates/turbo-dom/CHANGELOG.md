# turbo-dom changelog

Selected crate changes backfilled from the repository release history. Omitted versions do not imply no changes. Dates and the complete cross-crate history remain in the [root changelog](../../CHANGELOG.md). Release entries describe source changes; registry availability is established by the publishing workflow.

## [0.8.11] - Unreleased

Final coverage remains pending under the corrected LLVM mapper. Configured floors
and historical reports do not certify the final candidate; see the [coverage
closeout status](../../docs/RELEASE-v0.8.11.md#coverage-closeout-status).

The final family scope and later canvas/touch/npm binding changes are summarized
in the [release notes](../../docs/RELEASE-v0.8.11.md). Their host integration and
validation claims do not extend this crate's documented rendering or DOM contract.


- Preserve source-bound DOM conformance evidence as later layout, canvas and host work lands; the runtime measurement does not validate those subsystems.

- Correct document-mode attribute reads and toggles, processing-instruction values, adjacent insertion and other DOM mutation paths against targeted controls.
- Add per-Tree standard/recorded-Chrome policy, namespace-aware selector/attribute behavior, owner-mode PI parsing and bounded document clone/adoption fixes. Keep recorded Chrome differences explicit; pending WPT PI draft expectations are not adopted as current standards.
- Expand DOM WPT measurement and node/collection regressions. The sealed `1b6451543` five-run measurement completes all 401 variants through runtime bindings; provisional host, broader mutation, platform and consumer validation remain open.

See the [release notes](../../docs/RELEASE-v0.8.11.md) for validation status and deferred work.

## 0.8.10 — 2026-12-09

- Make deep parser cloning/counting iterative; widen `core::Soa.attr_count` from `Vec<u16>` to `Vec<u32>` so large attribute lists do not wrap. Rust code naming that field's type must adapt; packed parser consumers must update together.
- Return shared computed-style maps on the no-shadow path, cache bare ID lookup by tree version, and remove allocations from common sibling/element paths.
- Preserve template ownership and parser node moves during incremental document streams. Tighten mutation and selector behavior against recorded Chrome controls.

## 0.8.9

- Reuse shared computed-style maps and version-cached tag-name queries for repeated native reads.
- Keep the npm Rust CSS backend opt-in; its certified default-adapter caches do not change generic embedder cache admission.

## 0.8.8

- Preserve parser compatibility mode through native/WASM adapters, clones and resets.
- Preserve document/base URL behavior through connected mutations, adoption and history changes; strengthen selector reentry and invalidation guards.

## 0.8.7

- Add shadow-inclusive document checkpoints, cascade revisions and stylesheet snapshots for host caches.
- Add conditional unreachable-storage collection and version-owned sibling ranks. Collection retains pin/budget rules; a checkpoint is not permission to read stale layout.
- Add the bounded computed-style engine behind `computed-style-grammar`; the npm CSS default remains JavaScript.

## 0.8.6

- Build ordinary SoA parses through an index-arena tree sink, retaining the selectedcontent fill path and differential parser controls.

## Earlier releases and consolidation

The 0.6.0 consolidation established this crate's place in the shared family.
Older API, CSS, layout and host integration work is retained in the root release
history; this backfill does not infer a feature's first release from its current
presence. Existing source examples below the README's upgrade notes describe
the current API, while Chrome fixture versions describe the control actually
recorded, not a promise that every fixture was refreshed for 0.8.10.

Earlier consolidation and release history: [root changelog](../../CHANGELOG.md).
