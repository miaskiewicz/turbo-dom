# v0.8.8 V8 validation and restart checklist

Current update: 2026-12-01. The historical assignment below is superseded for
platform acceptance by [the final native/package receipt](../tools/parity/evidence/v8-158-final-native-package-ci.md):
CI on `5444d3eb` passed all 27 jobs, including both Windows variants. Newer npm
fixes have separate validation and do not change Rust/Cargo/V8 sources. Permanent
SDK distribution, publisher migration and the full prerelease mutation sweep
remain outstanding; no tag or publication is authorized by this checklist.

Historical 2026-11-29 assignment. Original worktree:
`/Users/grzegorz/github-flux/turbo-dom/.worktrees/v088-v8-oracle-sequence`.

## Current authorized scope

Finish the affected regression mutation checks, merge verified fixes into
`release/0.8.8`, and hand off to the other turbo-dom agent. The full 25-shard
mutation sweep, Windows builds, publishing, portable SDK distribution and further
turbo-test work belong to the later release workflow, outside this assignment.

## Completed

- [x] #480 V8 upgrade, #383 completion callbacks, #501 time-zone overrides and
  #300 DOM fast calls integrated into release merge `18cb17ee`.
- [x] Actual macOS and Linux ARM64 V8 SDKs built and focused tests passed.
  Chrome Stable reference: 158.0.8127.88 / V8 15.8.62.31. Reverify official
  Stable before new V8 builds or oracle recordings.
- [x] User accepted turbo-test same-binary Fast API on/off validation: counters
  confirmed dispatch; loaded debug medians 692ms on vs772ms off. Further
  release performance work is deferred.
- [x] Linux ARM64 core default coverage passed 100%,14573/14573 lines, and
  grammar-feature coverage passed 100%,18187/18187 on `cb89d966`.
- [x] Linux ARM64 browser-env coverage passed 97.62%,24935/25542 lines, above
  unchanged97.6% floor on `daa4c4a1`. Container exited0 with pinned image.
  Lib tests:981passed,6ignored. ARM64 does not establish x86_64 coverage.
- [x] Focused normal,attach,snapshot controls passed on `daa4c4a1`:28 snapshot
  tests plus two Chrome controls in each mode,90 tests total. Explicit startup
  and rehydration controls passed. This is not a full matrix rerun.
- [x] #553 broader pseudo-selector reentry audit explicitly handed off as #588,
  milestone v0.8.8. Focus-removal follow-up is #587. Downstream network parity
  is documented; no Surf work was performed.
- [x] Document-open escaped mutation caught by verified regression, release
  `daa4c4a1`; fixture packaging fix release `cb89d966`.
- [x] Attribute boundary/Latin-1 regressions verified realGREEN/mutantRED/
  restoredGREEN, merged release `fe4cd985`.
- [x] Same-document selector ownership retry regression verified and merged
  release `52c08aa1`.
- [x] Optional fast-api-profile counter/phase tests verified with feature enabled:
  12caught,1mutation-induced compile failure, merged release `fd5fc14e`.
- [x] Real nested V8 cancellation regression distinguishes caught=true and
  isolate active=false; originalGREEN,OR-to-AND mutationRED,restoredGREEN,
  merged release `fb6f3da7`.

## Final scoped result

- [x] All 140 selected affected mutations accounted for: 108 caught across
  original and verified regression-test replays, 31 mutation-induced compiler
  failures, and one surviving mutation classified conditionally equivalent
  under the established selector/query/cache invariants. The survivor was
  not killed; supporting connected/detached controls passed and the exact
  limitation is preserved in the consolidated evidence.
- [x] All verified regression tests committed for release integration.
  Final selector commit: `993ff3b5bdf046ae948ecdf35e0c5ce07bbed897`.
- [x] All owned compiler/test/mutation processes exited. No full sweep running.
- [ ] Release owner confirmation of final selector and documentation integration,
  followed by quiet handoff. No further runtime checks in this lane.

Result lineage spans frozen daa4 source, later test-only regression commits and
an explicitly enabled optional profile feature. It is not a single full-sweep
result or a claim that every changed repository file was mutated.

## Durable evidence and restart safety

All paths below are persistent and must not be cleaned. Inspect process state
before resuming; never restart a still-running test or overwrite an output.

- Original `.evidence/chrome158/mutation-daa4c4a1/`: complete140-mutant inventory,
  exact affected diff, primary/replay outcomes, tools and SDK environment.
  Original default graph:89caught,21missed,30unviable; follow-up receipts use
  changed tests and optional-feature graph. Do not mislabel original outcomes.
- `tools/parity/evidence/affected-mutations-daa4.md`: consolidated lineage.
- `.worktrees/v088-merged-coverage/.evidence/chrome158/coverage-cb89-turbo-dom/`
- `.worktrees/v088-merged-coverage/.evidence/chrome158/coverage-cb89-grammar/`
- `.worktrees/v088-merged-coverage/.evidence/chrome158/coverage-daa4-browser-env/`
- `.worktrees/v088-merged-coverage/.evidence/chrome158/snapshot-daa4/receipt.json`
- `.worktrees/v088-mutation-fix/.evidence/`:attribute/owner/profile RED/GREEN.
- `.worktrees/v088-termination-regression/.evidence/termination-regression/`
- Original `crates/turbo-dom-v8/.download/`:SDKs,source archives,bindings,tools.
- Original `.evidence/chrome158/oracle/`:preserved official Chrome binary.
- Full acquisition process and primary sources:`docs/CHROME-UPDATE-ORACLE.md`.

No tag or publication from this lane. The release owner coordinates branch
integration and has pushed the verified commits under the user's authorization.

Final cross-graph outcome mapping: original `.evidence/chrome158/mutation-daa4c4a1/aggregate-cross-graph-1.json`.
