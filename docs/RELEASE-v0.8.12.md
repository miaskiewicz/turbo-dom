# v0.8.12 release checklist

Local branch: `codex/release-0.8.12`, based on latest fetched `origin/main` at `c64645c5b9c167266a4249f6fc79e1edf68c239b`.

No release PR, tag, remote CI dispatch or publication is authorized for this round. Do not change the V8 fork. Each issue needs a current-source reproduction, a complete acceptance review, a fix, meaningful regression tests and local checks before completion.

## Release preparation

- [x] Fetch origin/main and create local release branch.
- [x] Snapshot all 29 open issues and their comments.
- [x] Read and save issue comments; classify fork dependencies.
- [x] Assign 27 no-fork issues to GitHub v0.8.12; keep #613/#682 in v0.9.0 pending fork-boundary verification.
- [ ] Batch 1: #687 editability, #688 focus reentry, PR #692 with two adversarial rounds.
- [ ] Subsequent batches: 2–3 issues per local branch; test then merge locally into codex/release-0.8.12.
- [ ] Bump every DOM/npm/parser release version to 0.8.12; retain independently versioned forks.
- [ ] Prepare changelog and release-note stubs.
- [ ] Review PR #692 round 1: correctness, selector semantics, coercion and lifecycle.
- [ ] Fix and verify round-1 findings.
- [ ] Review corrected PR #692 round 2: hostile inputs, realms, snapshots, bounds and performance.
- [ ] Fix and verify round-2 findings.
- [ ] Merge reviewed PR #692 locally into codex/release-0.8.12.
- [ ] Complete all no-fork issue fixes and regression checks.
- [ ] Update all relevant crate docs and final release notes.
- [ ] Run relevant local release gates; record exact source/results.

## Issue scope

For every behavior change, review upstream WPT coverage. Add relevant WPT sources and their resource pins to the reusable harness with reviewed Rust browser-env and npm adapters. Preserve separate Chrome and strict DOM modes. Report expected failures, unexpected failures and unexpected passes independently in both modes. Do not count unsupported adapters or incomplete files as passes, and do not change strict expectations to encode a Chrome quirk.

| Issue | Work | Status |
|---|---|---|
| [#290](https://github.com/miaskiewicz/turbo-dom/issues/290) | browser-env XML: quadratic entity expansion is stopped with 'Entity too big' where Chrome builds the document | Needs current-source reproduction and full acceptance review |
| [#613](https://github.com/miaskiewicz/turbo-dom/issues/613) | feat(v8): expose typed-array Fast API argument type (FastApiTypedArray / typed-array CType) | Rescoped issue: review no-fork helper/docs separately from fork-level tests; leave fork-required part in v0.9.0 |
| [#614](https://github.com/miaskiewicz/turbo-dom/issues/614) | perf(browser-env): add fast-call getters (nodeType, childElementCount, classList.contains, numeric computed style) | Needs current-source reproduction and full acceptance review |
| [#615](https://github.com/miaskiewicz/turbo-dom/issues/615) | feat: fast-call-friendly no-alloc accessors (buffer/scalar) for hot geometry/pointer/text reads | Needs current-source reproduction and full acceptance review |
| [#667](https://github.com/miaskiewicz/turbo-dom/issues/667) | SVG geometry and animation parity beyond v0.8.11 | Needs current-source reproduction and full acceptance review |
| [#668](https://github.com/miaskiewicz/turbo-dom/issues/668) | Fixed containing blocks: vertical writing, 3D and mixed transforms | Needs current-source reproduction and full acceptance review |
| [#669](https://github.com/miaskiewicz/turbo-dom/issues/669) | fix(cssom): complete bounded counter-style math evaluation | Needs current-source reproduction and full acceptance review |
| [#670](https://github.com/miaskiewicz/turbo-dom/issues/670) | Complete browser-aligned frame-aware layer and visibility evidence | Needs current-source reproduction and full acceptance review |
| [#671](https://github.com/miaskiewicz/turbo-dom/issues/671) | npm DOMTokenList: complete token validation, indexed properties and realm parity | Needs current-source reproduction and full acceptance review |
| [#672](https://github.com/miaskiewicz/turbo-dom/issues/672) | fix(raster): complete CanvasPattern sampling and alpha parity | Needs current-source reproduction and full acceptance review |
| [#673](https://github.com/miaskiewicz/turbo-dom/issues/673) | fix(canvas): integrate real CanvasImageSource pixels and lifecycle | Needs current-source reproduction and full acceptance review |
| [#674](https://github.com/miaskiewicz/turbo-dom/issues/674) | Complete transformed fixed layout for general flex, grid and auto-height | Needs current-source reproduction and full acceptance review |
| [#676](https://github.com/miaskiewicz/turbo-dom/issues/676) | Triage and address npm DOM WPT parity gaps | Needs current-source reproduction and full acceptance review |
| [#677](https://github.com/miaskiewicz/turbo-dom/issues/677) | Complete extreme-input PI attribute ordering parity | Needs current-source reproduction and full acceptance review |
| [#678](https://github.com/miaskiewicz/turbo-dom/issues/678) | Reduce HTML PI sentinel fallback parse cost | Needs current-source reproduction and full acceptance review |
| [#679](https://github.com/miaskiewicz/turbo-dom/issues/679) | Preserve UTF-16 in large HTML PI inputs | Needs current-source reproduction and full acceptance review |
| [#680](https://github.com/miaskiewicz/turbo-dom/issues/680) | Stop checkable activation on native listener termination | Needs current-source reproduction and full acceptance review |
| [#681](https://github.com/miaskiewicz/turbo-dom/issues/681) | Preserve radio indeterminate state across document adoption | Needs current-source reproduction and full acceptance review |
| [#682](https://github.com/miaskiewicz/turbo-dom/issues/682) | Rust: preserve inherited indexed writes on live collections | Fork-dependency review: binding lacks supported receiver accessor; do not guess V8 stack slots |
| [#683](https://github.com/miaskiewicz/turbo-dom/issues/683) | npm: reconcile AbortSignal Web IDL prototype with native Node Request | Needs current-source reproduction and full acceptance review |
| [#684](https://github.com/miaskiewicz/turbo-dom/issues/684) | browser-env: named iframe WindowProxy lookup returns undefined | Needs current-source reproduction and full acceptance review |
| [#685](https://github.com/miaskiewicz/turbo-dom/issues/685) | TextDecoder: fatal ISO-2022-JP split escape errors poison later decode calls | Needs current-source reproduction and full acceptance review |
| [#686](https://github.com/miaskiewicz/turbo-dom/issues/686) | Selection.toString: paragraph followed by BR emits an extra newline | Needs current-source reproduction and full acceptance review |
| [#687](https://github.com/miaskiewicz/turbo-dom/issues/687) | isContentEditable caches stale inherited state after contenteditable changes | Needs current-source reproduction and full acceptance review |
| [#688](https://github.com/miaskiewicz/turbo-dom/issues/688) | Focus reentry in blur handlers diverges from Chrome in browser-env and npm | Needs current-source reproduction and full acceptance review |
| [#689](https://github.com/miaskiewicz/turbo-dom/issues/689) | Match Chrome range value decimal serialization for step=any and large magnitudes | Needs current-source reproduction and full acceptance review |
| [#690](https://github.com/miaskiewicz/turbo-dom/issues/690) | npm TextDecoder fatal streaming recovery and profile parity | Needs current-source reproduction and full acceptance review |

| [#694](https://github.com/miaskiewicz/turbo-dom/issues/694) | fix(browser-env): CSS media condition export calls page-replaced String | Needs current-source reproduction and full acceptance review |

| [#693](https://github.com/miaskiewicz/turbo-dom/issues/693) | fix(raster): transformed fixed descendants lose ancestor position on static screenshot path | Needs current-source reproduction and full acceptance review |

## Review and validation record

PR #692 original head: `e17234235e1fc50f00b561ae03ca03a2a24b08d6`. Isolated review checkout: `/Users/grzegorz/.codex/worktrees/pr692-adversarial/turbo-dom`. No review verdict or merge has been claimed yet.

Do not infer a full issue fix from bounded subset tests or historical v0.8.11 evidence. Host integration and current runtime regressions must be checked where the issue requires them.
