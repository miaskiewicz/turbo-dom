# V8 158 native SDK and package acceptance

[Full CI run 46648251213](https://github.com/miaskiewicz/turbo-dom/actions/runs/46648251213)
completed **successfully** on `5444d3eb6cc4597fe0d141c9db87988a0d3b95fa`. All six Windows/Linux
native lanes passed fork tests, doctests, browser-environment default, host,
split-install and startup-snapshot tests, actual Cargo package verification and
execution of the extracted package's identity, fork-marker, task-callback and
timezone contracts. Default variants passed Clippy. The shell SDK-negative
controls ran on Linux defaults; Windows and SIMD skips retain their existing
workflow conditions. Every source-SDK build step was skipped: the reviewed
finite SDK artifacts were restored and their original provenance preserved.

| Target | Variant | Successful job | Extracted-package artifact |
|---|---|---:|---:|
| `aarch64-unknown-linux-gnu` | `default` | 142645180678 | 15490877195 |
| `aarch64-unknown-linux-gnu` | `simdutf` | 142645179936 | 15490971674 |
| `x86_64-pc-windows-msvc` | `default` | 142645180606 | 15491998509 |
| `x86_64-pc-windows-msvc` | `simdutf` | 142645180837 | 15493452288 |
| `x86_64-unknown-linux-gnu` | `default` | 142645180416 | 15490662161 |
| `x86_64-unknown-linux-gnu` | `simdutf` | 142645180639 | 15490973522 |

All six actual packages have 163 files and identical SHA-256
`dab432defb5ab7ee9872e1405f73c7eb4e874278f7ea6f9a67b6847274fe82f7`.
Their canonical payload hash is
`50600bb2a0e16809c75efc9246cc0fd30cda6e7800231069989163d8d822dd84`;
the generated source tree remains
`1391a347cb1408b70c1beb3ec7ed4a9c6d452346c6a6ac6227686c48809d6599`.
The [machine receipt](v8-158-final-native-package-ci.json) binds each current
job, artifact ZIP and log hash, SDK archive/binding and original member hashes,
original SDK source/validation identities, and executed extracted contracts.
Raw proof files are retained in `/Users/grzegorz/github-flux/turbo-dom/.worktrees/v088-v8-oracle-sequence/.evidence/chrome158/final-native-package-46648251213`; these worktree-local files are
ignored by Git and must be preserved before deleting the worktree.

The existing accepted local macOS ARM64 default package/link and SIMD fork
proof remain separate, as documented in
[the build record](../../../crates/turbo-dom-v8/CHROME-158-BUILD.md) and
[oracle inventory](../../../docs/CHROME-UPDATE-ORACLE.md). Together these provide
the agreed eight SDK-pair scope. This run adds no Mac SDK build or duplicate Mac
package-execution claim.

Earlier failures remain classified in the machine receipt: run 46544121599
stopped Windows generation on host-dependent path ordering (and a separate
README guard); run 46544865954 passed Windows native runtime tests but stopped
package inventory validation on native listing separators. The final run
validates both fixes without changing package bytes, SDK pins or tar/source
checks. Prior logs and artifacts remain under
`/private/tmp/dom-480-platform-evidence/`; the accepted ARM SDK/provenance files
are also preserved in the oracle worktree's `.evidence/chrome158/ci-sdk-46495582726/`.

The newer npm-only tip `05726e31049936f62a5b4aad7739229dcc866fb1` has no Rust, Cargo, V8-pin
or embedded-runtime source changes versus this CI source. Its npm fixes and new
oracle data have separate acceptance; this native receipt stays bound to
`5444d3eb6cc4597fe0d141c9db87988a0d3b95fa`.

This completes the agreed #480 generator/SDK/native/package acceptance scope.
`published`, `releaseReady` and publication-route flags remain false. Permanent
SDK distribution and executable publisher/tag wiring remain separate prerelease
gates; no registry upload, tag or publication occurred. Surf/Deno extension
acceptance and universal browser parity are separate consumer claims.
