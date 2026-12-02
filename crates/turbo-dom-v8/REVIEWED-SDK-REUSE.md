# Manual validation SDK reuse

The `CI` workflow has an explicit `workflow_dispatch` boolean,
`reuse_reviewed_linux_x64_sdk`, defaulting to false. It is unavailable to reusable
workflow callers; PR and publication/tag validation continue to build V8 from
source. When manually enabled it reuses only the two reviewed Linux x64 candidate
artifacts from run `46354648489`, source commit
`977bf533914eb75ec3d5560fee7d66705af62cf8`. Browser-env coverage reuses the same
default candidate. All runtime, negative-policy, Clippy and coverage gates still run.
Other platforms continue to build from source.

`reviewed-sdk-candidates-158.json` is a validation-only allowlist, separate from
active SDK pins. It expires conservatively at December 14, 2026 00:00 UTC. Missing,
expired or mismatched artifacts fail the manual run; they do not select a different
artifact, download an upstream archive, or silently build a replacement. The
workflow downloads only the finite artifact IDs using `actions/download-artifact@v4`
and read-only Actions permission. Its ZIP hashes record the actual reviewed
downloads and are audit-only in CI: `actions/download-artifact` extracts the
container before the helper runs, so CI does not enforce the ZIP hash. The restore
receipt explicitly records `containerZipVerified: false` and
`payloadFilesVerified: true`. The verifier independently requires the exact reviewed manifest hash
and every extracted file hash (including `args.gn` and the original pins).

The verifier requires the original source repository commit, target, variant,
manifest schema and candidate qualification. It checks that the candidate's
`sourceIdentity` matches its own pins and that `sdk_bundle_158.identity` matches the
current pins. Every byte is checked before the four SDK environment variables are
emitted. Restore output must be absent, preventing stale output reuse. The archive
is restored at `gn_out/obj/librusty_v8.a`, preserving the existing policy gate's
expected layout. Original `args.gn` and a restore receipt are uploaded separately;
reused SDKs are never uploaded as fresh candidates from the current commit.

The candidate's `runtimeAcceptanceEstablished: false` and `published: false` stay
unchanged. Successful validation does not modify pins, approve publication, or
establish portability. The publication route remains blocked independently.

Offline controls: `python3 -m unittest discover -s crates/turbo-dom-v8/scripts
-p test_reuse_candidate_sdk_158.py`. The normal generator/script guard discovers
these controls automatically. Actual candidates were downloaded and fully
verified/restored on November 30, 2026; no compiler or runtime gate was run by this
source-only change. The separate local ZIP hash check does not change the CI
receipt qualification.
