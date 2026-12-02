# Chrome 158 local crate packaging

For the active published fork, permanent SDKs and authorized publishing path, see
[README.md](README.md) and [PUBLISHING.md](../../PUBLISHING.md). The commands below
remain local preparation/verification tools and do not upload.

`package_158.py` creates a reviewable local crate artifact. It never contacts a
registry or publishes, and it does not change the release preflight guard. The
pinned `rusty_v8` source archive must be present locally; the generated crate
must first be written using `generate_158.py --write`. The output directory
must not already exist and must be outside the generated crate.

```sh
python3 crates/turbo-dom-v8/scripts/package_158.py \
  --archive /path/to/rusty_v8-548adfd54db42c670e0f3fd42211c3af109c0a73.tar.gz \
  --out /path/to/new-evidence-directory
```

The script checks the source archive and patches against `pins-158.json`,
regenerates the complete crate tree and compares every byte with the local
crate before copying it. Cargo then enumerates the package and creates the
`.crate` using `--offline --no-verify --exclude-lockfile`. The package inventory,
manifest identity, original manifest, license, native binding shim and other
packaged source bytes are checked against the regenerated tree. Output contains
`source/`, `target/package/`, `package-list.log`, `package.log` and a JSON
receipt with source identity, package hash, file count and explicit false flags
for publication, native SDK validation and Cargo's consumer verification.

`--no-verify` does **not** compile the crate, prove a platform SDK is present,
verify Deno compatibility, establish downstream acceptance or make the artifact
publishable. Do not remove the release preflight until SDK distribution,
checksums, all supported targets, actual Cargo package consumer verification
and the release route have been validated. Historical 150 packaging remains in
`release.py`; it is a separate path and must not be pointed at this candidate.

A local macOS run on 2026-11-28 produced 163 files and archive SHA256
`dab432defb5ab7ee9872e1405f73c7eb4e874278f7ea6f9a67b6847274fe82f7` against
generated tree SHA256
`1391a347cb1408b70c1beb3ec7ed4a9c6d452346c6a6ac6227686c48809d6599`. This
receipt identifies that local run, not a published crate or SDK artifact.

## Portable SDK preparation (158 only)

`Rust` bindings and the patched native archive must travel together. The additive
`scripts/sdk_bundle_158.py` route copies the exact bytes already recorded in
`pins-158.json` into a new directory with `sdk.json`. It does not download, upload,
run a compiler, or establish new native-platform acceptance. The manifest binds
source, V8 revision, patches, generated tree, target and feature variant; verification
also hashes both actual files. No mutable URL or original machine path is required.

```sh
python3 crates/turbo-dom-v8/scripts/sdk_bundle_158.py create \
  --target aarch64-apple-darwin --variant default \
  --archive /path/to/reviewed/librusty_v8.a \
  --binding /path/to/reviewed/src_binding.rs --out /path/to/new-sdk-bundle
```

Transfer the whole directory unchanged using an independently authenticated route.
On a fresh checkout of the same reviewed source, after copying the pinned upstream
source archive and SDK bundle locally:

```sh
python3 crates/turbo-dom-v8/scripts/generate_158.py \
  --archive /path/to/pinned-source.tar.gz --write
python3 crates/turbo-dom-v8/scripts/sdk_bundle_158.py verify \
  --target aarch64-apple-darwin --variant default --bundle /path/to/sdk-bundle
python3 crates/turbo-dom-v8/scripts/package_158.py \
  --archive /path/to/pinned-source.tar.gz --out /path/to/new-package-evidence \
  --sdk-bundle /path/to/sdk-bundle --target aarch64-apple-darwin --variant default
```

`verify` prints a JSON environment map, not executable shell text. The final command
loads that map directly, explicitly selects the target and variant, and **omits**
`--no-verify`: Cargo must compile the actual packaged consumer successfully before
`cargoPackageVerified` can be true. It remains an offline operation and may fail if
that checkout lacks required registry/toolchain caches. It does not execute runtime,
callback, timezone, browser-env, snapshot or downstream gates; `nativeSdkValidated`
and `published` remain false. The default command without a bundle retains its
original local `--no-verify` behavior.

Before a future publisher migration, run `sdk_bundle_158.py matrix BUNDLE...` over
all eight target/variant directories. The required targets are macOS ARM64, Linux
ARM64, Linux x64 and Windows x64, each default and simdutf. This command requires
actual matching bytes and unique reviewed pins for every pair. Recorded pins now
cover all eight maintained target/variant pairs, retaining their original build
provenance. Current Windows/Linux native and packaged/extracted execution is bound
to the [final receipt](../../tools/parity/evidence/v8-158-final-native-package-ci.md);
existing macOS proof remains separately scoped. Never add hashes or acceptance
for an unbuilt platform. A complete byte matrix is not release approval: exact
graph validation, downstream acceptance and distribution gates remain mandatory.

`.github/workflows/publish.yml` intentionally retains its unconditional 158 blocker
and does not invoke the historical 150 route. The separate historical
`release.py` and `generate.py` helpers remain unchanged. This
preparation does not authorize a tag, registry write, or replacement of that guard.

Offline tooling controls (synthetic bytes, not SDK acceptance):

```sh
python3 -m unittest discover -s crates/turbo-dom-v8/scripts -p 'test_sdk_bundle_158.py'
python3 -m unittest discover -s crates/turbo-dom-v8/scripts -p 'test_package_158.py'
```

The local macOS ARM64 default preparation was exercised on 2026-11-30 using
archive `c0fb08bd40b347ae58583c420193c9a1ef990221c58592d53b796fd2584d1665`
and binding `d9bd6f77bfcfc6910c68c13c6894b55c4f11773888a4fd786045a6de1fa055c0`.
The copied bundle verified after relocation while canonical originals remained
untouched. Actual Cargo packaged-consumer verification succeeded; its 163-file
`.crate` SHA256 is
`dab432defb5ab7ee9872e1405f73c7eb4e874278f7ea6f9a67b6847274fe82f7`.
A separate binary depending on Cargo's extracted package then linked and ran,
asserting runtime `15.8.62.31-rusty`, JavaScript `6 * 7 == 42`, native
`Pacific/Auckland` timezone override and matching Intl default. Its log SHA256 is
`f77991fe95d31f8e38bc05e1a84a53d25b3e5e61514c9862d17e8f1c49f8b1c9`.
Local detailed receipts are preserved under the preparation worktree's
`.evidence/sdk-portable/ACTUAL-VERIFICATION-RECEIPT.json`. This is a scoped
macOS default package/link smoke, not the full fork/browser-env/downstream gate,
other-platform acceptance, SDK publication or release approval.

## Offline aggregate evidence audit

The next source-only step is `release_158.py audit-plan --evidence FILE.json`.
[RELEASE-AUDIT-158.md](RELEASE-AUDIT-158.md) specifies every required field and the
trust boundary. It checks actual local SDK, source archive, crate and log bytes,
all eight target/variant records, runtime/link/callback/timezone evidence and both
extracted-consumer build and execution records. It never converts a CI candidate
manifest into runtime acceptance. A complete local audit still reports
`releaseReady: false`, `published: false`, `publicationRouteEnabled: false`, and
unresolved permanent-distribution/authorization blockers. Finite execution receipts
are now recorded separately; this audit command supplies no permanent artifact URLs.

For repeatable execution of an extracted candidate and exact completed platform
CI provenance, see [PLATFORM-ACCEPTANCE-158.md](PLATFORM-ACCEPTANCE-158.md).

## Same-job CI candidate package execution

A freshly built SDK's hashes cannot be approved pins before its tests have run.
`verify_package_158.py --ci-sdk-candidate DIR` is an additive validation-only mode
for that bootstrap case. It does not replace or relax `--sdk-bundle`: that mode
continues to require reviewed native pins and the existing exact bundle manifest.
No SDK acquisition, uploader, registry command or publication gate is added.

Candidate mode is restricted to producer GitHub Actions, with nonempty run/job
identity and a full `GITHUB_SHA` exactly equal to the candidate's original build
commit. The target/variant and full source/patch/generated-tree identity must
match. Every SDK directory member must be nonempty and regular and its hash
must match the exact candidate inventory, including `args.gn`, original pins,
archive, binding and optional native-toolchain receipt. Published or already
promoted candidate metadata is rejected. This is a trusted same-job CI boundary,
not an external cryptographic execution attestation or permission to reuse an
arbitrary old candidate on a different commit.

The verifier regenerates the source, runs actual Cargo package verification on
that reference with the verified candidate SDK (no `--no-verify`), and compares
its complete canonical distribution payload to the supplied candidate `.crate`.
It then compiles and executes the original candidate's extracted identity,
fork-marker, callback and timezone tests. The reference-package operation is
not substituted for extracted execution. Build bypasses are removed from both.
All candidate files and metadata are checked again after compilation/execution;
changes suppress the success receipt. None of these operations writes native
SDK pins or changes the original candidate's qualification flags.

For a future CI step after the normal SDK/runtime gates have passed:

```sh
python crates/turbo-dom-v8/scripts/package_158.py --out "$RUNNER_TEMP/package-158"
# SOURCE_ARCHIVE is the actual checksum-verified source file already downloaded
# by generate_158.py in this job; TARGET and VARIANT are its exact matrix pair.
python crates/turbo-dom-v8/scripts/verify_package_158.py \
  --candidate "$RUNNER_TEMP/package-158/target/package/turbo-dom-v8-158.0.0.crate" \
  --archive "$SOURCE_ARCHIVE" --ci-sdk-candidate "$RUNNER_TEMP/sdk-candidate" \
  --target "$TARGET" --variant "$VARIANT" --out "$RUNNER_TEMP/extracted-158"
```

The first command alone is source-only packaging, not acceptance. Success of the
second command produces `referenceCargoPackageVerified:true` and
`extractedContractsExecuted:true`, the exact executed contract names and log
hash, both raw crate hashes, their canonical payload hash, all SDK member hashes,
source/patch identity, exact target/variant and original CI run/job/commit. It
retains `sdkCandidatePromotedToReviewedPin:false`, `releaseReady:false`,
`published:false` and `publicationRouteEnabled:false`. These are scoped execution
receipts, not automatic promotion into the release audit.

For the optional eight-pair aggregate package-execution claim in
`RELEASE-AUDIT-158.md`, review successful native execution receipts for all eight
target/variant pairs, identical canonical distribution payloads,
coherent source/patch identity and explicit SDK hashes, alongside the full fork
and browser-env runtime gates. The final producer commit's full CI/guards and
#553 evidence remain separate requirements. A failed, missing, only-compiled,
source-only or synthetic-control record cannot complete that matrix. A reviewed
older build's original provenance must remain distinct from later validation.

This addition has only pure Python synthetic controls locally. It supplies a
CI execution route, not a claim that the eight actual package runs have happened.

The CI V8 family now runs that package/extracted-contract step after its existing
fork, browser-env, split-install, snapshot and Clippy gates. Fresh same-job SDKs
use candidate mode; the existing reviewed finite-reuse path first creates and
verifies a bundle under active pins and performs actual Cargo package verification
with that bundle before extracted execution. Candidate-mode reference-package
logs, receipt, exact Cargo command and `.crate` are retained alongside the
original package, invocation and extracted runtime log, including on failure.
No SDK source build, publisher or resource/execution limit is added by this step.

Ticket completion does not require eight duplicate executions of a
platform-neutral package. The eight-package review described above is the
stronger future aggregate audit claim, not an extra #480 acceptance requirement.
For this ticket, retain the actual macOS default packaged-link proof, macOS
simdutf fork proof and the native SDK/ABI matrix with their original provenance,
and add coherent Windows/Linux package execution where needed through CI.
The user accepted the existing local macOS/Linux builds; do not rebuild or
transfer macOS SDKs merely to populate an inferred duplicate package matrix.

## Finite Windows/Linux CI reuse without rebuilding V8

The manual-only `reuse_reviewed_native_sdks` input (default false) is a validation
route for already built, reviewed Windows/Linux SDKs. PR/reusable/tag/default
source builds are unchanged. It reads the requested pair's active SDK pin, then
requires its original CI commit/run/artifact ID/ZIP hash and an actual successful
native runtime validation job for that same pair/source. For a separately
validated older artifact, the original source build and later validation source
remain distinct. Actual GitHub API metadata must agree, the artifact must not be
expired, and its ZIP must match the committed hash before extraction. No source
build is attempted if any prerequisite is missing or denied.

The existing verifier checks the exact original candidate schema/qualification,
full source/patch/generated-tree identity and every extracted member hash. The
actual archive and bindings must also match active native pins. The restore
receipt binds ZIP verification, original source/runtime job, artifact expiry and
current validation commit/run/job; candidate/publication flags remain false.
The original native-toolchain receipt is copied verbatim where present, never
relabeled as the current runner's toolchain. Downloads use the CI job's read-only
Actions token; no token is printed and no uploader or permanent distribution is
introduced. Only normal finite CI provenance artifacts are retained.

Once root has reviewed the successful current ARM default/simdutf run and added
its actual SDK hashes and artifact/job identities to the two active pins, the
shortest coherent Windows/Linux validation is the existing full manual matrix
with both reuse inputs enabled:

```sh
gh workflow run ci.yml --repo miaskiewicz/turbo-dom --ref release/0.8.8 \
  -f reuse_reviewed_native_sdks=true -f reuse_reviewed_linux_x64_sdk=true
```

The native-family route reuses the six reviewed Windows/Linux SDKs and retains
all current-source fork/default/host/split/snapshot/Clippy/package/extracted
checks. The second input also retains the existing reviewed default Linux x64
SDK reuse for the separate coverage job. It is not a request for six source
rebuilds. To diagnose just the ARM pair, also pass `-f v8_arm64_only=true`;
that remains partial validation and skips the unrelated families.

This proposal is based on exact integrated producer
`8c7661b9d682a0f1c613772cc4f26cce7645cb98`. At preparation time reviewed remote
artifacts exist for Windows x64 and Linux x64 default/simdutf; actual ARM SDK CI
46495582726 is still running. No ARM artifact ID or acceptance hash is invented
here, and the reuse mode must fail closed until its real approved pin metadata
exists. macOS remains the accepted existing local default package-link and SIMD
fork evidence: there is no claimed macOS 158 CI artifact and no new macOS build
or transfer just to duplicate the platform-neutral package check. Finite artifact
expiry is a troubleshooting constraint, not permanent public SDK availability.
