# tiny-skia canonical-window derivative

The 0.8.11 DOM-family update retains this derivative's independent published
version. Later family layout, canvas and raster work does not change this
package's source/ABI or turn historical SDK/decoder receipts into final-family
validation. Canvas capture and trusted touch use the existing V8/renderer graph;
they do not require a new derivative release or a new Fast API. Final family
checks still need exact source and artifact receipts. See the
[family release notes](../../docs/RELEASE-v0.8.11.md).

Status: `turbo-dom-tiny-skia` **0.11.4 is published** and used by the raster
crate's normal and dev aliases. It retains its independent version in the
0.8.11 DOM-family release. The registry version is immutable; changes to source,
metadata or notices require a new reviewed derivative version. Stock resvg keeps
upstream tiny-skia, crossing this boundary through owned RGBA8 bytes.

The sections below retain the source-audit, package-verification and integration
history. Earlier experimental status describes those stages, not the current
registry state. Current release steps are in [PUBLISHING.md](../../PUBLISHING.md). The
[guarded `1b6451543` DOM measurement](../../docs/evidence/dom-conformance-v0.8.11/full-mode-1b6451543/README.md) does not certify raster output,
foreign derivative builds or the complete 0.8.11 product distribution.

The independently versioned package is `turbo-dom-tiny-skia` **0.11.4**,
with Rust library `tiny_skia`. Upstream tiny-skia 0.11.4 is BSD-3-Clause; the exact
published archive is pinned in `pins.json`. Generation preserves its LICENSE,
source notices, dependencies and features, adds a derivative identity notice,
and changes only reviewed patch bytes and package metadata. Generated source,
archives and downloads are ignored; only the generator, pins, reviewed patches,
controls and documentation belong in Git. No copied upstream tree is committed.

Run offline infrastructure controls with:

```sh
python3 -m unittest discover -s crates/turbo-dom-tiny-skia/scripts -p 'test_*.py'
```

The accepted V2 patch includes compact-mask storage and fallible row budgets. Its
SHA-256 is recorded in `pins.json`; future changes require a fresh patch and tree
review. The generator refuses pending states or missing/mismatched identities.
No automatic `--update-pins` or permissive draft mode exists. Regenerate using:

```sh
python3 crates/turbo-dom-tiny-skia/scripts/generate.py --write
python3 crates/turbo-dom-tiny-skia/scripts/generate.py --check
```

`--download` is explicit. Both commands verify the upstream archive, every patch,
and the complete generated tree. Pending-state tests only prove infrastructure,
not the canonical-window implementation, pixels, memory bounds or compatibility.

## Historical activation checklist (completed integration route)

1. Obtain final prototype receipt: exact full backend test matrix, independent
   canonical/window crop comparisons, dimensions and compact-mask accounting;
   preserve negative/error controls. Re-review patch and tree identities.
2. Add a root workspace exclusion for this generated crate's infrastructure
   directory. Generated Cargo.toml includes its own empty `[workspace]` table.
   No root workspace member or global `[patch.crates-io]` override is appropriate.
3. Replace **both** normal and dev raster `tiny-skia = "0.11"` dependencies with
   the explicit alias `tiny-skia = { package = "turbo-dom-tiny-skia", version =
   "=0.11.4", path = "../turbo-dom-tiny-skia/crate" }`. Root Cargo.toml and locks
   are changed only in this isolated integration. Stock resvg remains on upstream tiny-skia;
   convert only through owned RGBA8 bytes, never fork-specific Pixmap types.
   Audit workspace forwarding first if the eventual implementation centralizes
   this alias. Do not replace the registry or force transitive consumers to fork.
4. Independently extend `scripts/check-versions.py` and its tests: generated
   fork version follows its own pins, not turbo-dom release version; verify both
   aliases, lib/package identity and exactly one fork lock entry. Existing generic
   path-dependency release-version checks need an explicit pinned-fork branch.
5. Prepare generation before **every** clean Cargo resolution point: CI normal,
   layout/raster/V8/MSRV/coverage/wasm/native jobs, mutation sweep, release,
   npm/pre-commit Cargo helpers and clean checkout instructions. Inventory all
   `generate_158.py` bootstrap sites and raw Cargo entrypoints, not just AVIF jobs.
   Add self-tests and regenerate-to-pin checks to the generator CI job.
6. Update `scripts/publish-crates.py`, its tests and publish workflow: generate,
   package/verify/publish this independently versioned crate and wait for its
   registry index entry **before raster**. Preserve normal Cargo packaged-consumer
   verification. Idempotent publication must consult fork pins, not release version.
7. Prove actual `cargo package` output contains correct license/notices, lib name,
   features and all required sources. Extract packages and build/test a fresh
   packaged raster consumer through registry version dependencies, without local
   path/global patches; include stock resvg and inspect the resulting graph.
   A source-only or `--list` dry run is not this proof. Publication of a future derivative needs separate
   explicit authorization. V8 158.0.0 is now published independently; its
   older publication blockers do not describe the current product route.
8. Run exact combined native/wasm/raster/complexity/coverage gates at unchanged
   floors, and consumer image/scene regressions, before claiming the fork ready.

That isolated experiment changed dependency aliases, lockfile, bootstrap,
version and publisher tooling for review. Those experimental commands did not
publish packages. Subsequent registry publication is a separate completed step;
future publications still require authorization.

## Executed local package route

Run actual verification without any upload:

```sh
python3 crates/turbo-dom-tiny-skia/scripts/verify-package.py --output /tmp/new-fork-package-evidence --target-dir /tmp/window-package-target
python3 crates/turbo-dom-tiny-skia/scripts/verify-raster-package.py --output /tmp/new-raster-package-evidence --target-dir /tmp/window-package-target
```

The fork package route also checks the extracted source with default features
disabled and `no-std-float` enabled. Both output directories must be new. Logs, actual `.crate` archives and receipts
remain in those directories. The final consumers name versions only; an isolated
Cargo directory source supplies the exact extracted packages and offline upstream
dependencies. No registry upload, path patch or verification bypass is used.
The full differential harness is `scripts/run-proof.py` in this directory and
uses release mode to keep the existing matrix bounded. Optional diagnostic feature
`window-prototype-stats` remains explicit and is absent from default builds.

## Installed-source and bootstrap checks

Generation uses Git to apply reviewed patches and writes generated metadata as
explicit UTF-8 bytes. Windows checkouts must retain LF source/patch bytes; native
text-mode CRLF conversion must not change the pinned generated tree.

`generate.py --check` verifies both reproducibility and the installed `--output`
source against the reviewed tree pin. Missing, edited, additional source files and
source symlinks fail closed. Only Cargo's root `Cargo.lock` and `target/` build
products are outside this source identity. Differential and package proof scripts
check this installed identity before consuming it.

Clean direct Cargo entrypoints use `scripts/prepare-generated.py`; the Linux
snapshot helper copies and verifies both generated dependencies before freezing
its source manifest. This does not choose or download a V8 native SDK.

The maintenance audit found all added window API functions within complexity 9.
The exact stock baseline retains three functions above that limit in these files
(`Mask::fill_path` 15, `Pixmap::decode_png` 11 and pipeline builder `compile` 16).
The original experimental patch made `RasterPipeline::run` complexity 11.
The separately reviewed third patch extracts compact mask row preparation: `run`
is now 7 and its new helper 5. Original patch bytes remain unchanged; the third
patch and regenerated tree have separate pins. No floor or limit was changed.
Infrastructure checks alone do not prove combined renderer acceptance; retain
the actual renderer and extracted-package controls for each new source revision.

## Fourth reviewed patch: compact source layers

`compact-source.patch` is appended after the original three immutable patches.
The eight reviewed source hashes are in `tests/compact_source/SOURCE-FREEZE.json`;
the generated tree pin also covers the updated derivative notice. The typed
`WindowSourceRef` / `WindowSource` carries genuine compact pixels with canonical
source geometry. Only nearest Pad, integer placement, identity destination
transform, and SourceOver / DestinationOut are admitted. Filtered images and a
full renderer cost/paint-work bound remain outside this API's acceptance.

The proof runner and actual extracted version-only package consumer both execute
all compact-source differential, causal, refusal/budget/atomicity and nested-mask
controls. The causal case compares the stock 23x1 source at placement 16777214
with a one-pixel retained destination at 16777216: the legacy rebased call differs
in four bytes, while the typed source preserves stock bytes. Tests also preserve
public Pattern/Shader/Paint Send+Sync and preflight the conservative 32-bit Gather
counter domain. No unsafe code is added. The no-std check requires core atomics;
no atomics-free embedded support is claimed. Allocation accounting excludes
unchanged upstream path/scan scratch, allocator overhead and producer resources.

## Fifth reviewed patch: original-geometry filtered source plans

`filtered-source.patch` is appended unchanged after the four prior patches. Its
three production file hashes and reviewed prototype receipt are preserved in
`tests/filtered_source/`. `ImageWindowSpec` fixes original source dimensions,
placement, transform and quality; `ImageWindowPlan` cannot replace that geometry.
Nearest and bilinear Pad preserve stock sampling and all four original clamped
neighbors. Full sources retain their original filter dispatch. Bicubic compact
sources are refused. Pattern/Shader/Paint sizes and Send+Sync remain unchanged.

Planning is a destination-free compact replay. `SourcePlanningCost` distinguishes
already-owned target storage from additional replay heap and logical probe stack,
including NoHit; it excludes inherited path/scan scratch and producer resources.
Checked conservative span/gather counters reject overflow before allocation. All
new fallible reservations and source/destination/capture checks precede writes.

The generated and extracted version-only consumers retain all 10 destination,
14 compact-source and 10 filtered-source controls. The extracted raster route
also runs the stock SVG byte boundary and filtered controls. Actual producer
original-grid resampling and complete operation budgets remain separate acceptance
work. No publication, speed or complete #582 acceptance is claimed.

## Exact sparse canonical sources

`WindowPixmap::plan_sparse_source` preserves the original image-draw or rectangle
pattern protocol and records the exact canonical source addresses used by retained
destination lanes. Image specs keep their original placement, Pad/filter and
transform. Rectangle specs keep the original source size, source/destination
transforms, rectangle, AA, Pad/Repeat and nearest/bilinear choice. Bicubic, Reflect,
arbitrary paths, strokes and external masks are not admitted by this API.

Planning makes two private replays: first count requests, then record each address
in a fallibly allocated atomic array. Sorting/deduplication happens in place.
`retained_bytes` reports retained capacity, not just unique-address length. Both
requested and allocator-reported capacity are checked against the budget; probe
and recorder stack are separate from heap payload. No source pixels or public
destination pixels are read/written during planning. No-hit still performs and
admits the first planning replay.

`SparseSourcePlan::indices` gives sorted original row-major addresses. The caller
generates genuine premultiplied RGBA in that order; `plan.source(bytes)` binds an
exact-length slice to that immutable private plan. No caller-supplied address table
can substitute missing/reordered coverage. Draw rejects foreign plan/destination
identity before stores, then changes only source lookup. Canonical shader seeding,
scan/tile/SIMD phase, filtering, edge spread and bilinear zero-weight neighbors are
retained. Plan and borrowed source remain `Send + Sync`; no unsafe or std-only
synchronization was introduced. The sixth maintained patch is `sparse-source.patch`.

`strict-warnings.patch` is a seventh mechanical patch: explicit borrowed return
lifetimes, removal of unused private reexports/imports and equivalent test constant
names. Global `RUSTFLAGS="-D warnings"` checks include this local dependency;
no warning allow/suppression is added. No-std is also checked with Rust 1.89.
