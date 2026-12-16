# Publishing turbo-dom

## v0.8.11 release order

Current preparation is local only. Do not open a PR, dispatch remote CI, push a
tag or publish as part of this docs refresh. The remote steps below describe a
later phase that needs the owner's separate authorization. The
[source-matched `1b6451543` DOM runs](docs/evidence/dom-conformance-v0.8.11/full-mode-1b6451543/README.md)
are retained on the qualified local Node26/macOS native host. Broader host and
mutation validation, artifact/platform matrices and downstream checks remain open.

The DOM-family and npm manifests are 0.8.11; product publication is pending.
The independently versioned
**turbo-dom-v8 158.0.0 is already published**, tiny-skia stays 0.11.4 and rav1d
1.1.0. Tagging and publication require the owner's explicit authorization.
After that authorization, use the agreed reviewed integration route and tag
the actual main merge commit (never the branch tip). A successful tag push
starts the gated product publisher; it is not itself proof that registries and
release assets are complete. Verify those results before announcing publication.

## Permanent V8 SDKs and crate prerequisite

The eight reviewed SDK bundles are permanent assets of
[the SDK release](https://github.com/miaskiewicz/turbo-dom/releases/tag/turbo-dom-v8-158.0.0).
`crates/turbo-dom-v8/sdk-release-158.json` binds compressed asset hashes, native
archive/binding hashes and exact source identity. The SDK tag does not trigger
the product's `v*` publishing workflow. No engine source or archive was rebuilt
or relabeled for promotion.

Restore a target/variant with the pinned helper:

```sh
python crates/turbo-dom-v8/scripts/release_sdk_158.py --out /path/to/new/sdk --target x86_64-unknown-linux-gnu --variant default
```

Its output supplies the four `RUSTY_V8_*` SDK variables. Export them before Cargo.
The published crate retains explicit matching-SDK enforcement; it never falls
back to stock upstream archives. Consumers may use permanent assets with this
helper rather than finite Actions artifacts or local Mac-only paths.

The V8 158 prerequisite above has already been published. To verify or repeat
that prerequisite on a reviewed release ref, dispatch the existing Publish
workflow with `publish_v8_158=true`; this is separate from product publication. Its eight native target/variant jobs run
actual Cargo package verification and execute extracted identity, marker,
callback and timezone contracts using those permanent SDK bytes. The dependent
registry job requires all eight successes, checks exact SDK/log/package hashes,
compares every distribution's source payload, and only then uploads the fork.
An existing registry version must match; failed network access is never absence.
After upload it fetches the registry crate and compares its source bytes again.
The old 150 publisher is never called. The offline `release_158.py`/audit tools
remain preparation tools; they do not themselves upload or authorize anything.

## Product release preparation

Synchronize the parser/npm and four DOM-family versions, path requirements,
Cargo/npm locks, README and CSS loader admission at 0.8.11. Rebuild parser and CSS
native/WASM artifacts; all four generated package versions must agree. Run:

```sh
python3 scripts/check-versions.py --tag v0.8.11
npm run check:css:host
npm run test:cov
npm run test:vitest
npm run test:jest
npm run conformance
```

The full CI workflow is the authoritative platform, Rust test, coverage,
complexity and artifact matrix; all unchanged floors must pass on the release
head. Use reviewed SDK delivery, never docs-only build bypasses for execution.
Keep the public API review and compatibility notes current. Package verification
must execute, and every `.crate` must fit crates.io's 10 MB limit. See
[release notes](docs/RELEASE-v0.8.11.md) and [building](docs/BUILDING.md).

Before requesting authorization for remote CI, sweep the root and every crate README, local
changelog, release/migration notes and package metadata. Backfill earlier changes
from recorded history; preserve historical controls and independently versioned
fork inputs. Commit all release preparation before requesting review. A new push
to a ready PR starts fresh PR CI; require green checks on that exact head before
merge/tag/publication, even when an earlier prepared head passed. Cancel obsolete runs;
use one complete CI run rather than several overlapping partial runs. Never
invoke the publishing workflow merely to obtain a CI result. Dispatch `ci.yml`
on the prepared release ref with `darwin=true`, `raster_only=false` and
`v8_arm64_only=false` to include macOS in that nonpublishing full run. Its manual
run must finish green at the exact reviewed runtime and workflow inputs; a partial
run is insufficient. Record the source head of each result. A later docs-only push
requires its own PR checks and does not relabel an earlier manual run. Mutation
testing is a separate workflow; a green `CI` run is not a mutation-sweep result.

If a PR route is separately authorized, require green checks on its exact head
and a merge commit. Otherwise obtain an explicit integration plan before the
remote phase. Fetch the actual main merge SHA and verify its two parents. Create an
annotated `v0.8.11` on that merge commit, then push it. Never tag the branch tip.
Pushing the tag is publication and requires the owner's explicit authorization.

Optional native Promise and HTMLCollection hosts have separate admission and
payload requirements. Parser/CSS artifact completeness does not certify either
host. Keep the [Promise inventory](native-promise/README.md) and
[qualified collection scope](native-collections/README.md) explicit; do not infer
foreign-platform execution from local receipts or schema tests.

## Optional native host release inventories

Parser/CSS completeness is separate from the two optional host families. The
prepared CI builds and tests Promise artifacts as `promise-host-node147-*` for
Linux x64 GNU, Linux arm64 GNU, macOS arm64 and Windows x64. There is no Promise
musl or macOS x64 inventory. The ABI147 loader rejects unknown or nonzero V8
pointer-compression/sandbox flags before loading the Promise addon. The builder uses the
running Node configuration; matching headers alone do not prove compatibility.
See the [Promise source and receipt rules](native-promise/README.md).

The collection job runs on macOS with the matching parser/CSS and Promise
artifacts. It builds API2 `collection-host-node147-darwin-arm64`, executes the
native behavior and coexistence controls, and uploads the binary with its
`.node.json` receipt. The strict collection inventory contains only Node26.11.0 /
V8 14.6.202.34-node.37 / ABI147, macOS arm64, pointer compression0/sandbox0.
Its encoded macOS13.5 deployment minimum is metadata, not execution proof on
all older macOS versions. See the [collection build rules](native-collections/README.md).

Both product publish and tag-aware resume assemble these families separately
before `npm run check:artifacts`. Promise assembly requires all four targets;
collection assembly requires its one qualified target. Missing, extra,
duplicate or stale receipts fail admission; assemblers do not replace existing
payloads. `python3 scripts/promise-host-artifacts.py check --target darwin-arm64`
is a partial local check. The unqualified check and bundle require the full
Promise inventory; `python3 scripts/collection-host-artifacts.py check` checks
the entire one-target collection inventory. `npm run check:artifacts` requires
all families plus parser/CSS native/WASM assembly. `prepublishOnly` does not
build these optional hosts; supply their qualified artifacts first.

These are prepared workflow requirements. Local macOS controls and structural
foreign-artifact tests are not foreign execution or full release-assembly
proof. No remote run or publication is authorized by this document. The frozen
`1b6451543` DOM measurement predates the later packaging and Promise admission
changes; retain its source identity and require exact-head release checks.

## Product tag workflow

`publish.yml` runs complete CI with macOS enabled, then verifies synchronized
versions and the actual registry V8 distribution. The crates job restores the
permanent Linux SDK, verifies V8 again, removes the temporary V8 patch and
re-locks, then publishes in dependency order: DOM, layout, tiny-skia derivative,
raster and browser-env. Existing versions are not overwritten.

The npm job bundles the five parser and five CSS native artifacts produced by
that exact CI run, assembles the separate complete Promise and qualified
collection inventories above, builds/assembles all four WASM targets, validates
inventories, versions/hashes and Linux glibc <=2.35, then publishes with scripts disabled.
The separate prebuilts job attaches native parser binaries to the product release.
The root parser crate is `publish=false`; there is no Python package here.

Monitor every job. Repair actual failures before rerunning failed jobs; registry
versions are immutable. Verify npm's version and packed payload plus all crate
versions from their registries. Only after actual registry verification tell
consumer owners to drop pre-publish patches and re-lock coherently. Validate
registry-only consumers before their own release. No successful SDK upload alone
establishes that product publication is complete.

## turbo-dom-rav1d

`turbo-dom-rav1d` is rav1d 1.1.0 with two changes: upstream's fix for
memorysafety/rav1d#1497 (`patches/on-error-frame-hdr.patch`), and every `extern "C"`
turned into `extern "C-unwind"` (159 sites). With both, turbo-dom-raster can catch a
decoder panic and paint a broken image instead of the process aborting (turbo-dom#535).
[crates/turbo-dom-rav1d/README.md](crates/turbo-dom-rav1d/README.md) has the details.
No rav1d source is committed. `scripts/generate.py` rebuilds the crate from the
checksum-pinned upstream `rav1d-1.1.0.crate`, and CI (`guards`) checks that it reproduces
the pinned tree (`generate.py --download --check`).

It is outside the workspace and outside the tag release. turbo-dom-raster depends on the
published version (`rav1d = { package = "turbo-dom-rav1d", version = "=X" }`), so a new
version must be on crates.io before the turbo-dom-raster change that uses it is pushed.
1.1.0 was published on 2026-11-19 by this procedure.

1. Change the patches or the transform, add a test to `scripts/test_generate.py`, and bump
   `version` in `crates/turbo-dom-rav1d/pins.json`. A published version is immutable, so
   every change needs a new version.
2. Accept the reviewed tree and run the self-tests:
   ```bash
   python3 crates/turbo-dom-rav1d/scripts/generate.py --write --update-pins
   python3 -m unittest discover -s crates/turbo-dom-rav1d/scripts -p 'test_*.py'
   ```
3. Generate a copy **outside the repository**. Inside it, and above all inside a git
   worktree, cargo walks up into the turbo-dom workspace and refuses to build the crate.
   Then dry-run the publish:
   ```bash
   out=$(mktemp -d)/turbo-dom-rav1d
   python3 crates/turbo-dom-rav1d/scripts/generate.py --write --output "$out"
   (cd "$out" && cargo publish --dry-run --allow-dirty --no-default-features --features bitdepth_8,bitdepth_16)
   ```
4. Point turbo-dom-raster at the copy with a temporary, uncommitted root `Cargo.toml`
   `[patch.crates-io] turbo-dom-rav1d = { path = "<out>" }`. Then run the AVIF gates:
   `cargo test -p turbo-dom-raster --features avif --lib` (the corrupt-AVIF fuzz child takes
   about 40 minutes in a debug build) and clippy for the default, `avif` and `jxl` builds.
5. Publish with a crates.io token that can publish new crates. Keep the token out of shell
   history and logs:
   ```bash
   (cd "$out" && CARGO_REGISTRY_TOKEN="$(tr -d '[:space:]' < <token file>)" \
     cargo publish --allow-dirty --no-default-features --features bitdepth_8,bitdepth_16)
   ```
6. Remove the temporary `[patch]`. Bump the requirement in `crates/turbo-dom-raster/Cargo.toml`,
   run `cargo update -p turbo-dom-rav1d`, and check that `cargo metadata --locked` passes.
   Commit `pins.json`, the patches and the lockfile together, then push.

To retire the fork, switch turbo-dom-raster back to `rav1d` once upstream publishes a release
that has the #1497 fix and an unwinding C ABI (memorysafety/rav1d#1521). Keep the
single-threaded `catch_unwind` decode in `src/avif.rs`. Then remove `crates/turbo-dom-rav1d`
and its CI guard steps.

## Lazy npm CSS payloads

The plain `build`, `build:wasm:pkg` and `build:wasm:web` parser commands retain their
existing feature sets and outputs. The package carries the layout engine's existing
bundled-font attribution/license files and copied-code notices alongside the CSS
binaries; font programs stay inside the payload rather than being duplicated as
standalone package files. CSS uses an explicit optional `css-backend`
feature with separate output names; it never overwrites parser `index.js`, types,
`.node` or WASM files. Native builds preserve caller cache/jobs/flags and the
existing napi-rs dynamic-CRT policy for musl. `./css-wasm` exposes the optional web
initialization module without adding a runtime selection mode.

`npm test`, `test:cov`, `test:vitest` and `test:jest` require real matching CSS
payloads before their behavior suites. Optional backend absence can remain a
runtime compatibility path for parser-only injection, but cannot make full
integration/release tests silently exercise only the old partial cascade.
`check:css:host -- --native-only` loads only native code and does not inspect or
load WebAssembly. Manual `prepublishOnly` requires the complete release matrix;
a host-only build cannot publish an incomplete package.

For restricted local builds, provide explicit cached build tools:

```sh
export TURBO_DOM_WASM_BINDGEN=/path/to/cached/wasm-bindgen
export TURBO_DOM_WASM_OPT=/path/to/cached/wasm-opt
npm run build:css
```

These are build-tool paths, not runtime modes. Both must be present. This route
runs locked **offline** Cargo, requires wasm-bindgen to match `Cargo.lock` exactly,
then uses the reviewed wasm-opt117 with `-Oz` (`BINARYEN_CORES` defaults to1).
It never invokes wasm-pack's installer or falls back to another/unoptimized
payload. Node/web packages are assembled in scratch space and replace their prior
working output only after every stage succeeds. With neither override, the
existing wasm-pack build route remains available for CI. `plan --target <triple>`
prints commands without invoking compilers/tools; its source path is a hint,
while actual copy paths come from post-build locked Cargo metadata, including a
Cargo-config-only `target-dir`.

Lazy refers to loading: the existing single npm bundle now includes additional
CSS bytes, so parser-only download size is **not** claimed unchanged. Measure the
full multi-platform tarball separately. Actual cold-load/retained-byte metrics and
independent parser startup comparisons remain integration gates; logical
`retainedBytes` is a shared CSS-payload lower bound, not a heap/RSS measurement.

### Shared CSS WASM assembly

`npm run build:css` builds both raw generated CSS WASM targets and then runs
`npm run assemble:css`. Individual `build:css:wasm:*` commands are intermediate
builds; run assembly after both before packing. The assembler preserves existing
`pkg-css`/`pkg-css-web` loader and exact declaration paths while sharing one
byte-identical WASM file under `css-wasm`. It changes only each generated loader's
leading type-reference comment, records original/output/body hashes, and rejects
unreviewed imports/snippets, mismatched binary bytes or declaration drift.
`check:artifacts` requires this assembly and the complete native matrix. Raw
private `pkg-css*/turbo_dom_css_bg.wasm` paths are no longer distributed; the
exported web initializer and explicit bytes/module injection remain supported.
The [historical package-size measurements](docs/benchmarks/README-HISTORY.md#css-adapter-and-packaging-checkpoints--v087)
retain the host-only receipts and their limits. Optional native CSS platform
packages from the old design were not shipped by this assembly change.

## Canonical-window raster implementation dependency

`turbo-dom-tiny-skia` 0.11.4 has independent reviewed source/archive pins in
`crates/turbo-dom-tiny-skia/pins.json`; it does not follow the DOM release version.
Only raster's normal/dev aliases select it. Upstream resvg remains on stock
tiny-skia, separated by the existing owned RGBA8 image boundary. No global patch
or registry override should be introduced.

Clean Cargo entrypoints first run `python3 scripts/prepare-generated.py --download`
(source preparation only; the separate V8 SDK policy stays fail-closed). The
publisher waits for the generated derivative's registry entry before packaging
raster. Every actual package keeps Cargo's verification enabled. These local source proofs do not authorize publication on their own; the active
V8 and product publishing gates above still apply.

The local `verify-package.py` and `verify-raster-package.py` controls under the
derivative's scripts directory create actual archives, verify them and execute
version-only extracted-package consumers via a temporary directory source mirror.
They upload nothing and do not prove that any registry version is available.
The latter packages the derivative, DOM, layout and raster in dependency order,
then checks a stock-resvg inline SVG pixel through raster's fork-backed painter.
See the derivative README for source identities, commands and remaining release
gates.

## Resume the v0.8.8 tooling failure

The immutable annotated `v0.8.8` tag points to `82d00da4e3a320aa9a18325f610c13a4fc233db2`.
Its full tag CI passed in run `46889075533`; publication stopped before the first
DOM-family upload because Cargo could not select the removed path-source V8
package with `cargo update -p`. V8 158.0.0 was already published and verified.

`publish-crates.py drop-v8-patch` now resolves Cargo metadata first, requires the
single matching registry V8 distribution, and rejects any other lockfile change.
The `Resume v0.8.8 publication` manual workflow keeps release tools separate from
the tagged source. Its gate requires the exact original annotated tag, commit,
all 33 successful CI jobs, version preflight, and five live binding artifacts.
It reuses those original tested native binaries and the original npm build and
payload checks. No tag is moved, Rust source changed, or coverage floor relaxed.

The workflow supports `publish=false` for source and package-list checks without
uploads. The fixed helper and all five package-list checks also ran locally on the
real tagged source. Dispatch with `publish=true` to resume only publication, not
the full CI matrix. Run the tagged-tree guard before checking out the separate
release-tool tree, so its duplicate guard is not treated as package source. Cargo's packaged-consumer verification remains enabled; uploads
are idempotent and each crate waits for its registry index entry before the next.
Only notify downstream consumers after actual registry publication is verified.


## DOM suite on each release

Run the [reusable DOM suite](harness/dom-wpt/suites/dom-401/README.md) from clean
release source. Keep its fixed 401-variant list for this release. First check
local WPT inputs with `npm run conformance:dom:check -- --wpt /path/to/wpt`, then
prepare and execute the five-run controller via `npm run conformance:dom:release`.
Record new builds, preflight, raw journals/reports and scoped comparisons outside
the checkout. Keep prior proofs unchanged. This release gate does not promote
provisional hosts or claim the remaining 432 of the pinned 833 DOM variants.
