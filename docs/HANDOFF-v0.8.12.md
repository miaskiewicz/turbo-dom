# v0.8.12 release handoff

Status: current #615/#668/#674 code batches are merged and pushed. This is the
completed handoff for the remaining release work; v0.8.12 itself is not released.

## Release boundary

Work only on `codex/release-0.8.12`. The completed code merge, independently verified on the remote, is
`047d0b127932cf6202b9fdb73e3981fae2508111`. A later documentation-only commit
adds this handoff; `final-handoff-inventory/FINAL.json` records its final remote SHA.
The user permits local feature branches, reviewed merges, release-branch pushes
and closure of genuinely completed issues after push verification. **Do not open
a release PR, tag or publish v0.8.12 yet.** Versions still read0.8.11 pending the
final coordinated version bump. Published0.8.11 artifacts remain separate proof.

The user now asks to finish the current work, merge validated changes, then leave
this handoff for everything remaining. Do not start the four untouched feature
issues or the later test expansion during this final batch.

Twenty of26 eligible issues are closed: #290, #614, #615, #669, #671, #676,
#677, #678, #679, #681, #684, #685, #686, #687, #688, #689, #690, #693,
#694 and #696. Six remain open: #667, #668, #670, #672, #673 and #674.
Closing triage does not mean every raw WPT result passes.

Keep #613, #680, #682 and #697 on the deferred runtime track. Those have specific
SDK/runtime capability boundaries; do not describe the failed routes as a proof
that every imaginable no-fork design is impossible. #683 is separately deferred
OPEN by the user's explicit choice to keep Node Request/fetch compatibility.

## Already merged and pushed

PR #692 received two adversarial review/fix rounds before release integration.
PR #695 was integrated at `de9e7830641a2faf7f1dce65193ca7c9a47b927a`, preserving
the contribution's history. Its actual static-fit red/green tests, full changed
unit coverage and independent controls are in
[the checked-in proof](evidence/dom-conformance-v0.8.12/pr695-static-kerned-fit/README.md).
The old intrinsic-size WPT still fails identically before/after; its strict
diagnostic retains nonzero exit and raw images. Do not call it a new DOM pass.

The bounded #668 border-query repair was pushed at
`be458d443e99bf8ddeb614e7b6b6289efe1c6ab7`. All123 scoped units pass; its exact
changed scope is85/85 unit lines and20/20 source branch arms. The full #668
transform work is separate. See
[the query proof](evidence/dom-conformance-v0.8.12/issue668-target-query/README.md).

#676's complete401-original triage was merged and pushed at
`d9f5f34070bec5a3d151baf8cb27b9023eefd51d`, then closed with readback verification.
The35 immutable packets, current-source join and primary normative review retain
all raw failures, unsupported URLs and provisional hosts. Native strict own-key
ordering remains open as #697; the Proxy experiment was rejected for real
callback/write regressions. None of its source was merged. See
[the parent disposition](evidence/dom-conformance-v0.8.12/issue676-triage-complete/DISPOSITION.md).

## Current batch: source and acceptance state

| Issue | Actual merged work and proof | Remaining scope |
| --- | --- | --- |
| #615 | DONE: feature389588f43 merged and remote-verified at3de82d4, issue closed after readback. Six genuine UNIT and two first-call GlobalAlloc tests pass; old API and errors unchanged. Handwritten source scope136/136 lines,26/26 arms; raw generic branch maps retained. Strict Layout all-target Clippy and CC9 pass. | No further producer work in this batch. The caller still owns live freshness, frame/scroll/zoom state and Rect storage. No end-to-end live Fast/no-allocation claim. Checked proof: `docs/evidence/dom-conformance-v0.8.12/issue615-buffered-geometry/`. |
| #668 | DONE for the current increment: sourcefcb2f972f, audit41605c9, checkpointa93153619 and final tests/proof4e81a4bcd merged and remote-verified at047d0b127932cf6202b9fdb73e3981fae2508111. Joined247/247 selected transform/flex units and strict Layout/Raster all-target Clippy pass. Transform scope includes ALL66 new function bodies and joined shared-path lines:1171/1171 mapped UNIT lines,418/418 source arms, no production exceptions. The repeated owner predicate was removed only after a closed immutable-predicate proof. | Broad #668 stays OPEN: general perspective/3D paint, broader ownership/writing/mixed-context and consumer acceptance remain outside the proved increment. All20 strict diagnostic rows remain executable with a genuine nonzero result; no fake PASS/ignore/XFAIL. Final source/binary/raw maps: `docs/evidence/dom-conformance-v0.8.12/issue668-final/README.md`. |
| #674 | Bounded code DONE and pushed at021216741620c96724c3b3aaa3cae39e8ac54f80; sourcea2c7526f, proof466c83de. Genuine22 retained native/Chrome geometry, allocation and returned-style-token rows pass;53 selected units and strict checks pass. Earlier225/225 lines82/82 arms have an exact byte join. New raw scope853/854 lines305/318 arms retains one line/thirteen independently proved defensive outcomes; none is called executed. Owned Taffy package proof passes118 actual extracted tests, version-only consumers and no-default checks. | Broad #674 remains OPEN for the general flex/grid/auto-height and host requirements in its issue body. Keep CSS64 limited to the exact source/font/context/scale/input domain. The independently named turbo-dom-taffy0.8.3 must publish before Layout at final release time. Actual package and source proof is in `docs/evidence/dom-conformance-v0.8.12/batch10-674/native-css64/`. |

These are source-specific results. Do not relabel an old executable, old source
map, dependency-only addon load or source-only review as a final-candidate pass.
The whole #668/#674 tickets remain open until their stated remaining scope and
host acceptance are actually satisfied; a bounded increment is not whole-ticket
completion.

## Exact coverage and integration meaning

The transform report is **not** an aggregate claim that every new private adapter
or derivative arm executed. It measures the transform-touched paths plus their
joined shared-path production lines, and the complete66 new transform functions.
The separately scoped #674 adapter retains raw853/854 lines and305/318 arms;
one line/thirteen defensive outcomes have exact independent call-path proofs.
The derivative retains raw354/356 lines and131/136 arms, with two lines/five
proved defensive outcomes. Raw maps and code guards remain intact. Those paths
are not mislabeled executed. Reachable counter overflow, nonfinite requests,
resource limits, source changes and cache boundaries have actual tests.

The joined run caught one historical refusal expectation after the newer cascade
correctly discarded a negative flex-grow literal. The original Chrome158 fixture
is unchanged and SHA-pinned, with all25 records retained. Only record23 is newly
admitted; its real style must omit both grow and shorthand, selecting the existing
typed initial grow0, then satisfy every original owner/target geometry check.
All other historical refusal checks, including positive overflow record24, remain.
The original pseudo-case boundary is unchanged. This is stronger real output
validation, not a rewritten Chrome oracle.

Public TreeView custom-marker tests exercise the real product extension API on
actual parsed nodes. They do not prove browser-generated before/after/list-marker
layout or close #670. CSS reftest source/reference fidelity and independent Chrome
pixel alignment are separate outcomes: the retained font-policy pixel failures
stay raw FAIL. No new distinct DOM WPT URL credit follows from these scene tests.

## Remaining work after this batch

| Issue | Starting point; avoid duplicate work |
| --- | --- |
| #667 SVG | Existing SMIL tracking, initial/shadow discovery, SVGLength/layout provider and simple native text mapping already exist. Revalidate them first. The prepared bounded next case is real same-font `<text>AB<tspan>CD</tspan>` source mapping/geometry. Do not fake DOM nodes or paint text without provenance. |
| #670 layers/generated content | Existing host frame-layer APIs and top-layer order exist. Actual missing pixels remain for generated before/after layout and authored backdrop paint. Source joins alone do not add those pixels. Use current Chrome158 membership/order/style/revision controls, no fake overlays or second CSS engine. |
| #672 patterns | Prepared work separates transforms actually used by a draw from discarded/reset/unrelated CTMs. Preserve creation-time copied pattern pixels, origin/taint and stale-source checks. General transformed sampling/precision remains explicit; do not turn unsupported pixels into placeholders. |
| #673 image sources | Existing lazy trusted decoded-pixel/resolver path exists. Next bounded drafts cover real integer translation/1:1 crop, close/resize state and short palette/tRNS decode admission. Broader sampling, network/blob/SVG/media and transfer support needs genuine proof. No tagName replay or fabricated pixels. |

Read-only preparations are in `.evidence/issue667-670-next-prep/` and
`.evidence/release-0.8.12/canvas-next-batch-be458/prep-r1/`.
They are plans/fixtures, not completed features or executed conformance tests.

After all eligible issues finish, the user requests **200+ additional distinct
original DOM WPT variants**, across Rust and actual npm native/WASM delivery,
with separate strict-DOM and Chrome158 conformance modes. Current credit toward
that later task is **zero**. The official pinned corpus has833 DOM testharness URL variants;
451 were already shipped, so382 remain. The source-backed handoff plan selects208 distinct
new URLs in26 bounded batches. See `.evidence/release-0.8.12/handoff-wpt-expansion-plan/`.
Its first eight original cases have a sealed twelve-resource static closure. Later
transitive/dynamic resource closure and genuine host routing still need review; no208-pass claim exists. Replaying the shipped451 URL union, counting modes,
counting raw scene points, CSS reftests or changing expectation metadata does not
create new DOM variants. Preserve source pins, resource closure/license, exact
subtest identities, original assertions, unsupported hosts and raw outcomes.

## Persistent checkouts and proof

Repository root: `/Users/grzegorz/github-flux/turbo-dom`.

The shared native validation checkout is `.worktrees/0812-batch1`. It is idle
now. Only the parent switches its branch, imports source and grants its jobs2 Cargo lease. The actual
manifest maps are authoritative. Earlier status messages overstated the source
counts by two: R26 has110 entries and R28 has111. Every actual mapped hash was
checked; no file was omitted. Do not repeat the stale112/113 narrative counts.

Source owners and immutable drafts:

| Area | Checkout / evidence |
| --- | --- |
| #668 main | `.worktrees/0812-parallel-668` branch `codex/0812-parallel-668` at41605c9c046cd70ba5c7d03a2650310a8f77ec37. Earlier R19–R29 packets are historical drafts. The final joined source is release047d0b127; final247-unit proof is Root `.evidence/release-0.8.12/combined-final-668-674-r3/`. |
| #668 public-input units | `.worktrees/0812-parallel-668-hit/.evidence/issue668-unit-gap-drafts-r22/`; actual four tests pass in R26. |
| #674 canonical source | `.worktrees/0812-parallel-674`; earlier checkpoint `daa7f80b5127d114c63a0a0285c2521d7da4f74c`. Canonical branch `codex/0812-674-native-adapter` is466c83de and its checked source was merged into release at021216741. Never discard the earlier bounded production/test changes when applying the adapter. |
| #674 owned package | `.worktrees/0812-parallel-668-target-query/.evidence/issue674-owned-taffy-package/shipping-r3-final/READY.json`, SHA256 `a38d15e610c8f509963737225544469c4f997fea146c6fb881341ab64475be18`. Final generated tree pin `7c630794577147a35170f9e52096f2dc9c839d4f57750ec1204ae14290b2fbda`; normal package archive SHA256 `3794240e54a7d1a71b98d4ef61e868344a6439b42070c2df24772c6f65803a6e`. Earlier R1/R2 tree hashes remain historical, not final. |
| #615 producer | `.worktrees/0812-parallel-671/.evidence/issue615/source-draft-r2/`; merged at3de82d4; Root actual proof `.evidence/release-0.8.12/issue615-buffered-r2/`. The rejected #676 facade remains separately isolated in that checkout; never stage it as part of #615. |

Parent native receipts live under `.evidence/release-0.8.12/`, especially
`parallel-668-r26-unit-edges/`, `parallel-668-r28-absolute-world/`,
`issue674-package-r1/` and `issue676-metadata-final/`.

The actual owned-package artifact, extracted sources, version-only consumer,
private Cargo home and complete command logs are restart-safe at
`/Users/grzegorz/.local/share/turbo-dom/proofs/0.8.12/taffy-package-r1`.
This is historical package-r1 proof, not the final derivative tree or crates.io publication.
The final owned package proof is `shipping-r3-final/READY.json` in the package
checkout below, with complete persistent `package-proof/` inputs.

Surf measurement/co-design proof is at
`/Users/grzegorz/github-flux/turbo-surf/.evidence/dom615-op-counts-20261229/`.
Its isolated diagnostic checkout/target is
`/Users/grzegorz/github-flux/turbo-surf/.worktrees/dom615-op-counts-20261229/turbo-surf`,
pinned to committed `a6141b654f7b0e6fd09571d42db6530430e61a8d`.
The active Surf release checkout has independent work; do not edit it or its SDK
pin. The diagnostic branch is unmerged/unpushed. Deno counts omit direct native
DOM callbacks, so zero does not mean zero native geometry work.

## Safe resume and final release gates

Read `.evidence/release-0.8.12/shared-build-slot.json` and confirm actual process
exit before taking the shared target. Stale markers and source-only drafts do
not own a live compiler. Keep at most jobs2 in the shared DOM target; Surf may
use its independent owned jobs2 target, and a separately granted parent auxiliary
lane may use jobs1. Do not benchmark under overlapping compilers/tests.

Preserve all source guards, failed logs, branch refs, exact-path stashes and
`.evidence` inputs. Never broad-stash, reset or clean another worker's files.
In particular, never stage/delete/copy/overwrite the user's untracked
`native-collections/collection-host.node-v147.darwin-arm64.node.json`.

The reviewed Chrome oracle is158.0.8127.88, executable SHA
`61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`,
under `.evidence/release-0.8.12/chrome158/`. Use the source-hashed approved probe
wrapper, fresh output and recorded binary pin. Never call historical156/159
captures fresh158 evidence.

The published0.8.11 SDK recovery input remains at
`.evidence/restart-safe-0.8.11-20261218/build-inputs/sdk/env.sh`.
Do not rebuild/change the V8 fork or silently alter the archive/bindings pins.
Use the existing Rust1.98.0 selective owned-unit instrumentation; deps and failed
or inventory-only profiles do not count as passing unit coverage. Keep the
actual source branch maps and honest unreachable proofs. Do not weaken CI floors
or bypass normal hooks. After source changes, run checks needed for those changes;
do not mechanically repeat full unaffected suites.

Once all feature/test work is complete: bump every public manifest and lock,
update release notes, prepare real package archives and validate consumer repins
against those exact archives. The new independently named Taffy derivative must
be generated in clean CI and published before `turbo-dom-layout`; a local path
patch alone cannot ship downstream. Only open the release PR when the user
authorizes it. No current handoff statement authorizes tagging or publication.

## Full inventory and next test plan

The machine inventories are under
`.evidence/release-0.8.12/final-handoff-inventory/`:

- `worktrees.json`: all61 registered checkouts, their exact branch/HEAD, existence,
  dirty state and target paths at capture. Three missing/prunable paths are marked
  missing; no old build is claimed to exist there.
- `branches.json`: all1,832 local branch refs and72 stashes at capture, including
  the immutable #668 recovery stash56d573023ed85164d7a69e77de915f57e138cb4e.
- `build-inputs.json`:148 selected persistent tools, SDK/env/bindings, binaries,
  wrappers, targets and pointers to the full detailed source manifests. Missing
  optional files are explicit. `issues.json` retains all26 milestone bodies and
  closure states. The final overlay below records changes since this inventory.

These are inventories, not a cleanup list. Preserve dirty checkouts and all refs.
A build cache is not source or acceptance proof. Do not copy an old artifact into
an active target to make it appear freshly built. All temporary-only package
proof inputs must have a checked persistent copy before ending this batch.

The next WPT task is concrete, not a claim of200 new passes. Read
`.evidence/release-0.8.12/handoff-wpt-expansion-plan/README.md`, `PLAN.json`,
`FINAL-MANIFEST.json`, `RESOURCES.json`, `FIRST-BATCH-RESOURCES.json` and
`PUBLISHED-EXCLUSION-PROOF.json`. It has26 batches of8,208 new original URLs,
206 source files, exact source Git blobs/SHA256 and the original license.
The first eight have12 retained static resources. Before later execution, seal
all transitive/dynamic resource, MIME/header and real-host prerequisites.

For each original URL retain independent Chrome158 output; npm native/spec,
native/Chrome158, WASM/spec and WASM/Chrome158; and actual supported Rust/V8-host
runs. Do not substitute native providers into a WASM delivery or invent an engine
for a missing host. Keep ordered original subtest names and callbacks, process
exit and teardown, raw FAIL/XPASS/timeout/error/unsupported separately. A failure
must not become unsupported merely to improve a result. Newly added modes,
resources, point samples and CSS reftests add no distinct-DOM-URL credit.

The user asked for relevant original WPT batteries alongside each feature fix.
Finish #667/#668/#670/#672/#673/#674 in bounded local branches,2–3 issues at a
time, while preserving these mode and host boundaries. Only after the eligible
issue work is complete should the separate208-case expansion begin. #683 remains
OPEN/deferred by explicit user choice to retain Node Request/fetch compatibility.

## Final integration record

The current three producer increments are all merged. #615 is remote-verified at
3de82d4619a7d794738d03817a5cee521c9b7338; #674 at
021216741620c96724c3b3aaa3cae39e8ac54f80; #668 and the final joined test/proof
commit at047d0b127932cf6202b9fdb73e3981fae2508111. `git ls-remote` independently
matched that last code merge. Final docs may advance the same release branch.

No compiler, test, profile export or benchmark remains in flight from this batch.
No release PR, tag, publication or manual remote CI was created. #615 is closed;
broad #668/#674 remain open. No other issue was closed by this final bounded join.
All six open issues and the deferred track are retained in the plans above.

The strict real-public-API example was run again on the joined code: all20 original
rows and full201-point stacks were retained, exit101. Its known old2D/huge-hit
mismatches and new explicit flat3D precision refusals are not a pass. Raw output
and exact source/binary commands are in the checked final transform packet.

CI formatting now names all five authored workspace crates explicitly. Cargo
`fmt --all` also walks checksum-pinned generated path dependencies and tried to
rewrite upstream Taffy source. The actual five-package check passes; derivative
source stays byte-identical to its checked generator/package proof. This does not
claim remote CI passed for the new release branch.

Preserved stable WIP objects include
`56d573023ed85164d7a69e77de915f57e138cb4e` (Shared exact R28 source) and
`5987bcde60b14c37868bf44672a0c93e2ed16c11` (canonical99-path pre-refresh source).
Their stash indices can move. Do not apply either over the final release join.
The local validation ref `codex/0812-final-668-validation`, canonical668 and674
refs, and all other registered worktrees remain preserved. See the final overlay
for exact checkout/ref state after handoff.


## Build and resume map

All paths below are under `/Users/grzegorz/github-flux/turbo-dom` unless absolute.
These are retained assets, not instructions to rerun all completed work.

| Asset | Persistent source / command / proof |
| --- | --- |
| Actual final unit build | `.evidence/release-0.8.12/combined-final-668-674-r3/build.py`, `build.json`, `cargo.log`, `binaries.json`; Root `target/`. Exactly two library UNIT executables, selected247 names in `selection.json`. |
| Actual unit run and maps | Same directory `runtime.json`, `tests/`, `unit-profiles/`, `unit.profdata`, `unit-merge-inputs.json`, `export.py`, `coverage.json`, `coverage.lcov`, `coverage-scope.json`, `UNIT-COVERAGE.json`. Only passing UNIT profiles count. |
| Final strict lint / diagnostics | Same directory `check.py`, `clippy.json`, `strict.py`, `strict.json`, `strict.log`. The strict example is intentionally an honest failure, not a shipping acceptance pass. |
| #615 no-allocation contract | `.evidence/release-0.8.12/issue615-buffered-r2/` and checked `docs/evidence/dom-conformance-v0.8.12/issue615-buffered-geometry/`; old allocating API positive control and first-call errors retained. |
| #674 native adapter | `.evidence/release-0.8.12/shared-674-unit-r10/`; checked `docs/evidence/dom-conformance-v0.8.12/batch10-674/native-css64/`; Shared owned `target/`. Exact defensive-path proofs and raw uncovered outcomes retained. |
| #674 extracted package | `.worktrees/0812-parallel-668-target-query/.evidence/issue674-owned-taffy-package/shipping-r3-final/` plus adjacent `package-proof/` persistent assets.118 actual extracted tests, real Cargo package verification, version-only consumers and no-default checks. |
| SDK / compiler | `.evidence/restart-safe-0.8.11-20261218/build-inputs/sdk/env.sh`; its archive/binding SHA guards. Rust1.98.0 and its LLVM22 tools; qualified Node26.11/ABI147. Exact paths/hashes in `final-handoff-inventory/build-inputs.json`. |
| Generated dependencies | `python3 scripts/prepare-generated.py --download`, `crates/turbo-dom-v8/pins-158.json`, tiny-skia pins and `crates/turbo-dom-taffy/pins.json`. Upstream Taffy archive SHA256 `7aaef0ac998e6527d6d0d5582f7e43953bb17221ac75bb8eb2fcc2db3396db1c`. Never format or hand-edit generated crate trees. |
| Native/npm bindings | Root parser, CSS, collection and promise addons; existing WASM outputs and original build wrappers. Inventory binds each file. No final release package build/version bump has been claimed. Keep the protected collection-host JSON separate and untouched. |
| Handoff recovery | `.evidence/release-0.8.12/final-handoff-inventory/FINAL.json`, `FINAL-OVERLAY.json`, `release-0.8.12.bundle` and bundle verification log. The original full inventories remain immutable capture-time records. |

To resume: read this file, final overlay and the exact issue body's remaining
scope. Choose2–3 bounded issues on local branches, reuse the proper owned target
and pinned SDK, add original relevant WPT batteries where sound hosts exist,
then review/fix and merge validated source into `codex/release-0.8.12`. The user
permits release pushes and genuine issue closure after merge verification. They
still forbid creating the release PR at this stage.

## All eligible milestone issues

The full issue bodies and capture-time states are local in
`.evidence/release-0.8.12/final-handoff-inventory/issues.json`. This table is the
same26-issue eligible set. A closed scoped ticket does not turn raw failures or
unsupported host features into passes.

| Issue | State | Title |
| --- | --- | --- |
| [#290](https://github.com/miaskiewicz/turbo-dom/issues/290) | closed | browser-env XML: quadratic entity expansion is stopped with 'Entity too big' where Chrome builds the document |
| [#614](https://github.com/miaskiewicz/turbo-dom/issues/614) | closed | perf(browser-env): add fast-call getters (nodeType, childElementCount, classList.contains, numeric computed style) |
| [#615](https://github.com/miaskiewicz/turbo-dom/issues/615) | closed | feat: fast-call-friendly no-alloc accessors (buffer/scalar) for hot geometry/pointer/text reads |
| [#667](https://github.com/miaskiewicz/turbo-dom/issues/667) | open | SVG geometry and animation parity beyond v0.8.11 |
| [#668](https://github.com/miaskiewicz/turbo-dom/issues/668) | open | Fixed containing blocks: vertical writing, 3D and mixed transforms |
| [#669](https://github.com/miaskiewicz/turbo-dom/issues/669) | closed | fix(cssom): complete bounded counter-style math evaluation |
| [#670](https://github.com/miaskiewicz/turbo-dom/issues/670) | open | Complete browser-aligned frame-aware layer and visibility evidence |
| [#671](https://github.com/miaskiewicz/turbo-dom/issues/671) | closed | npm DOMTokenList: complete token validation, indexed properties and realm parity |
| [#672](https://github.com/miaskiewicz/turbo-dom/issues/672) | open | fix(raster): complete CanvasPattern sampling and alpha parity |
| [#673](https://github.com/miaskiewicz/turbo-dom/issues/673) | open | fix(canvas): integrate real CanvasImageSource pixels and lifecycle |
| [#674](https://github.com/miaskiewicz/turbo-dom/issues/674) | open | Complete transformed fixed layout for general flex, grid and auto-height |
| [#676](https://github.com/miaskiewicz/turbo-dom/issues/676) | closed | Triage and address npm DOM WPT parity gaps |
| [#677](https://github.com/miaskiewicz/turbo-dom/issues/677) | closed | Complete extreme-input PI attribute ordering parity |
| [#678](https://github.com/miaskiewicz/turbo-dom/issues/678) | closed | Reduce HTML PI sentinel fallback parse cost |
| [#679](https://github.com/miaskiewicz/turbo-dom/issues/679) | closed | Preserve UTF-16 in large HTML PI inputs |
| [#681](https://github.com/miaskiewicz/turbo-dom/issues/681) | closed | Preserve radio indeterminate state across document adoption |
| [#684](https://github.com/miaskiewicz/turbo-dom/issues/684) | closed | browser-env: named iframe WindowProxy lookup returns undefined |
| [#685](https://github.com/miaskiewicz/turbo-dom/issues/685) | closed | TextDecoder: fatal ISO-2022-JP split escape errors poison later decode calls |
| [#686](https://github.com/miaskiewicz/turbo-dom/issues/686) | closed | Selection.toString: paragraph followed by BR emits an extra newline |
| [#687](https://github.com/miaskiewicz/turbo-dom/issues/687) | closed | isContentEditable caches stale inherited state after contenteditable changes |
| [#688](https://github.com/miaskiewicz/turbo-dom/issues/688) | closed | Focus reentry in blur handlers diverges from Chrome in browser-env and npm |
| [#689](https://github.com/miaskiewicz/turbo-dom/issues/689) | closed | Match Chrome range value decimal serialization for step=any and large magnitudes |
| [#690](https://github.com/miaskiewicz/turbo-dom/issues/690) | closed | npm TextDecoder fatal streaming recovery and profile parity |
| [#693](https://github.com/miaskiewicz/turbo-dom/issues/693) | closed | fix(raster): transformed fixed descendants lose ancestor position on static screenshot path |
| [#694](https://github.com/miaskiewicz/turbo-dom/issues/694) | closed | fix(browser-env): CSS media condition export calls page-replaced String |
| [#696](https://github.com/miaskiewicz/turbo-dom/issues/696) | closed | fix(browser-env): parse live HTML roots with scripting enabled so noscript stays inert |
