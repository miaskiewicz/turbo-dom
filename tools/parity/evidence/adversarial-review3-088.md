# Third focused adversarial review — v0.8.8

Base `402e2eb4f96387237f9f945d80f5d82aeb517248`. Four fresh reviewers covered
native lifecycle/reentry, npm label/form/style conformance, native CSS
budgets/protocols, and adapter/artifact integration. Suspicions were executed
before classification; no new native lifecycle or label association defect was
reproduced. The custom-element `document.open()` reentry suspicion matched fresh
Chrome in both native install paths and was not patched.

## Confirmed fixes

- Legacy JS computed-style caching used only the broad DOM version. Dirty form
  state could change `:checked` matching without changing that version, leaving
  fresh style calls stale. The cache now uses existing private CSS checkpoints
  plus document/version provenance. Twenty unchanged reads preserve exact cache
  identity with zero cascade attribute callbacks and no observer registration.
  Fresh Chrome form-state controls and archived/current causal RED/GREEN pass.
  Existing declarations remain snapshots and legacy `:focus` remains unsupported;
  this fix does not claim either feature. See
  [npm evidence](npm-label-association-round3.json).
- A deep native CSS request could clone every inherited context and path before
  rejecting its first over-budget target. Expansion now retains that first
  failing target and stops afterward, so the existing resolver preserves all
  earlier usage/style/route errors and owner/token checks. The recorded rejected
  1,024-node case changes from 1,023 cloned contexts / 525,824 copied path units
  to one clone / two path units. Linear ancestry work and vector reservation
  remain; this is not a hard global allocation cap or a latency measurement.
  See [native evidence](css-assembly-expansion-budget-088.md).

## Executed validation

- Integrated npm: 1,373 passed; 100% lines/functions, 97.41% branches, unchanged
  97.3 branch floor. Vitest32 and Jest3 pass. Extra integration49 assertions and
  a further actual Jest test pass on the combined source.
- Native protocol reviewer:167 Rust tests,28 fresh-addon tests,112 full-vs-assembled
  comparisons, strict all-target Clippy and CC9 pass. Context UTF-16 accounting
  is measured once per request; no extra per-target string traversal is added.
- Lifecycle reviewer:38 streams,9 focus,11 frozen-base and18 termination controls
  plus a fresh normal/snapshot custom-element reentry diagnostic pass. Production
  source is restored; the falsified suspicion is not counted as a fix.
- Npm reviewer: fresh120-phase mixed-root label corpus and14-phase supported
  form-state corpus pass; clone/adopt and JS/Rust capture inverses pass.
- Integration reviewer:49 installer/backend assertions, one actual Jest test and
  34 existing label/URL tests pass;876 literal native fixture includes remain
  inside the browser-env crate. See [integration scope](adversarial-review3-integration-088.md).
- Combined formatting and unchanged JS/Rust CC9 gates pass. All tracked `crates`
  inputs equal the accepted402e graph, preserving the prior core100%, browser97.6%
  and raster default/AVIF/JXL100% source scope; these were not gratuitously rerun.

The complete code checkpoint before these notes is27cd5132. The JSON receipt
records the full SHA, input tree identity, addon hash and log hashes. No new SDK,
PR, tag, publication or full mutation sweep was performed. CPU hotspot analysis
and subsequent efficiency experiments are a separate phase after rebuild.
