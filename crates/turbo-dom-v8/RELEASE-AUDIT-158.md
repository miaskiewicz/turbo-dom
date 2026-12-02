# Chrome 158 offline release evidence schema

This is the historical source-only preparation contract. The active authorized
publisher is `scripts/publish_158.py`; see [the publication receipt](../../tools/release/v8-158-published.json).
No active acceptance records are included in this offline schema. Run `release_158.py audit-plan --evidence /path/to/evidence.json` to
validate reviewed local evidence without network access, compilation, downloads
or uploads. The standalone `audit_release_158.py --evidence ...` has the same
contract. This offline tool retains its original blocked flags; the active workflow now
uses fresh eight-pair package/runtime evidence and registry byte comparison.

The validator checks trusted reviewer-supplied receipts and local file hashes.
It is **not** external cryptographic attestation that commands ran, that logs are
authentic, or that a recorded CI run belongs to the claimed source. Reviewers
must inspect original CI provenance and actual invocation/environment records,
including the four explicit verified SDK variables and absence of build bypasses.
Never relabel original CI source/run/job identity as the final release commit.

The JSON object has exactly these fields:

| Field | Required value |
| --- | --- |
| `schema` | integer `1` |
| `releaseCommit` | full lowercase 40-character frozen producer release commit |
| `pinsSha256` | SHA-256 of the exact reviewed `pins-158.json` bytes |
| `sourceArchive` | file record for the actual local upstream source archive, matching its pin |
| `delivery` | exactly `{"kind":"reviewed-local-transfer","permanentDistributionEstablished":false}` |
| `pairs` | exactly eight unique target/variant records described below |

A file record has exactly `path` (relative to the evidence JSON's directory) and
`sha256` (the actual file's SHA-256). Files must be nonempty regular files;
absolute paths, `..` components and symlink traversal are rejected. The evidence
root must itself be a resolved local directory. No artifact URL is invented or
required. A transferred bundle is usable locally; this does not prove permanent
SDK distribution. Finite-retention CI artifacts cannot be marked permanent.

The exact maintained pairs are these four targets, each with `default` and
`simdutf`: `aarch64-apple-darwin`, `aarch64-unknown-linux-gnu`,
`x86_64-unknown-linux-gnu`, and `x86_64-pc-windows-msvc`. macOS x64 and Windows
ARM64 are not implied. Unbuilt or unverified pairs stay missing; never synthesize
pins, runtime acceptance or logs to complete the matrix.

Each pair object has exactly these fields:

| Field | Required value |
| --- | --- |
| `target`, `variant` | one maintained pair |
| `sdkBundle` | relative directory containing the existing exact `sdk.json`/archive/binding bundle |
| `provenance` | original CI provenance object below |
| `runtimeVersion` | exact pinned V8 version with `-rusty` suffix |
| `checks` | all six checks below |
| `package` | file record for the actual `.crate` archive |
| `packageReceipt` | file record for the actual `package_158.py` or `release_158.py prepare` JSON receipt |
| `packagePayloadSha256` | canonical payload fingerprint computed by `audit_release_158.payload_digest` |

`sdk_bundle_158.verify` checks reviewed native pins, complete source/patch/tree
identity, exact archive/binding hashes and inventory for the requested pair. The
SDK's runtime-version pin is an identity check, not execution evidence.
`provenance` has exactly nonempty string fields `repository`, `workflow`, `runId`,
`job`, `sourceCommit`, plus `evidence`, a file record containing the retained
original CI job/provenance record for independent review. Repository is `miaskiewicz/turbo-dom`, runId is decimal,
and sourceCommit is a full lowercase commit. The original source commit may
predate `releaseCommit`; reviewers must establish that its native source/patch
identity matches the exact pins. No schema conversion from `candidate.json`
or automatic upgrade of `runtimeAccepted:false` is provided.

`checks` has exactly `runtime`, `link`, `callback`, `timezone`,
`extractedConsumerBuild`, and `extractedConsumerExec`. Each object has exactly:

- `passed`: boolean `true` after trusted review of the actual completed check;
- `log`: file record for that check's full retained invocation/result log;
- `archiveSha256`, `bindingSha256`: exact reviewed SDK pin hashes used by it.

Compilation alone cannot populate execution checks. Runtime/link/callback/timezone
checks must execute on the actual target/variant. The extracted-consumer checks
must compile **and run** the actual unpacked candidate using the explicit SDK
route, without `--no-verify`, docs-only flags or other skipped verification. A
smoke harness may depend on the extracted directory to test those bytes; this
must never become a path/git dependency or patch in the final published crate.
Reviewers must verify commands and environments in the hashed logs. Check records
bind their declared SDK archive/binding hashes and retained log bytes, but the
helper does **not** mechanically attest which extracted crate those commands
actually built or executed. Reviewers must verify the executed-crate-to-candidate-
archive mapping using the package artifact, extracted source and invocation/log
context. The audit cannot infer real execution or that mapping from arbitrary
log text.

The preparation receipt must have `cargoPackageVerified:true`,
`published:false`, and exact package name/version, upstream source commit/archive
hash, generated-tree hash, target, variant and candidate archive hash. Additional
preparation fields may remain, including `nativeSdkValidated:false`: the compile
receipt itself is not relabeled as native acceptance. Separate runtime checks
are mandatory. Final packaged `Cargo.toml` must not have path/git/workspace
sources or `[patch]`/`[replace]` overrides. Reviewed package source identity remains
the responsibility of the actual generation/package preparation operation; this
audit binds its trusted receipt to the exact inspected archive.

All eight archives must have the same canonical distribution payload, excluding
only Cargo-generated `Cargo.lock` and `.cargo_vcs_info.json`. The digest frames
sorted UTF-8 member names and contents separately with 8-byte big-endian lengths;
unsafe/duplicate members and wrong manifest identity are rejected. Tar/gzip
metadata does not affect it. This is distinct from each archive file's SHA-256.

Successful output states `reviewedEvidenceComplete:true` and lists the verified
pairs and payload digest, but **always** retains `releaseReady:false`,
`published:false`, `publicationRouteEnabled:false`, and the blockers
`PERMANENT_DISTRIBUTION_UNREVIEWED` and `PUBLICATION_NOT_AUTHORIZED`. Failure also
keeps all three false. Neither success nor a manually edited receipt authorizes
removing a workflow block, creating a tag, publishing a GitHub release, uploading
SDKs or writing a registry.

Future publication requires separately reviewed permanent SDK delivery and
explicit user authorization, immutable registry identity comparison before any
skip, an actual upload implementation, post-upload byte verification, and a
clean registry-based consumer graph before downstream patches are removed.
Those actions are intentionally absent here. Pure Python synthetic tests of
this schema establish tooling behavior only; they provide no platform or SDK
acceptance.
