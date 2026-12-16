# Chrome 158 platform and package validation history

This record distinguishes completed original CI execution from local SDK transfer,
package execution, and publication. None authorizes a tag or registry write.

Current fork publication and all eight permanent SDK bundles are documented in
[the maintained README](README.md) and [publication receipt](../../tools/release/v8-158-published.json).
The incomplete ARM64 inventory and pending recipes below describe the older
pre-publication checkpoints, not current platform availability. Product 0.8.10
CI is recorded separately in [the release notes](../../tools/parity/README.md#historical-checkpoint-notes).

## Completed original CI

[Run 46375446888](https://github.com/miaskiewicz/turbo-dom/actions/runs/46375446888)
executed source `5de280838572cbd5d67fd4d1e5c83d910377da67`:

| Target / variant | Job | Final result |
| --- | --- | --- |
| Windows x64 default | 141701784546 | passed |
| Windows x64 simdutf | 141701784729 | passed |
| Linux x64 default | 141701784844 | passed, reviewed SDK reuse |
| Linux x64 simdutf | 141701784593 | passed, reviewed SDK reuse |
| Linux ARM64 default | 141701784562 | failed generating bindings after native archive completed |
| Linux ARM64 simdutf | 141701784640 | failed generating bindings after native archive completed |

Each successful job executed fork regressions/doctests, browser-env default and
host-internals/test-support suites, split installation and startup snapshot
installation. Strict browser-env Clippy passed in the default Windows and Linux
x64 jobs; the SIMD jobs intentionally do not duplicate that step. This is not a
claim that the whole workflow passed: its guards job also failed before the later
reviewed OWNED inventory correction. The source identities must not be relabeled
as a later release commit.

The Windows candidate ZIPs were downloaded on November 30 and their SHA-256 and
every member hash checked against original candidate manifests. Both candidates'
package/version/source/V8/patch/generated-tree identities equal the current fork
pins. Original source/run/job/artifact identities accompany the new Windows SDK
pins. Both archives are `d886d46a97b38dec2c43f916b5f6695850b2809ca11f3d4328931bfcd58a2f6a`;
both bindings are `029c85783ef46cd793de3511fab718c8d533fd62049988f1f17b384345f686c0`.
The default ZIP is `3b5039983937b58325fc587db64efdd7712ed7c8f59e82c8d28f5932adc73b76`
(artifact 15368089622); SIMD is
`b4ad333854620ea2afe2b3af477e7f4bd0391625b361d0910ae3ed301e624425`
(artifact 15365449169). These finite CI artifacts are not a permanent SDK service.

The Linux x64 candidate ZIPs from original source
`977bf533914eb75ec3d5560fee7d66705af62cf8`, run 46354648489, were also downloaded
and checked against the existing reviewed-candidate ZIP, manifest and every
member hash. Successful reuse/runtime validation belongs to run 46375446888,
source `5de28083`, not the original source-build run; both identities accompany
the new pins. Default artifact 15352635657 ZIP is
`2c3dbc7f49823564d6098d3febb882a88fd933106daedd33524541c398189700`, SIMD artifact
15352670656 ZIP is `1f56f79214f0ad1c6a57404f13befa103dd21cd64e0d74ae126fad68b53c145b`.
Both native archives are `851254a89431abc4e53cf1a31616f6a54ff65f179f7df3df81bcb56d12e77698`
and bindings `b8155c3f25a1d6ff3dc8f4625db5872f21240bd38552143db0072615d7a5a149`.
Seven of eight pairs now have reviewed byte pins; Linux ARM64 simdutf remains
missing. Completed prior local macOS and Linux ARM64 runs remain scoped evidence;
there is no new local SDK build or runtime execution in this follow-up.

ARM64's actual failure is libclang diagnostics from libc++ `cstdint`:
`reference to unresolved using declaration`, followed by a pointer-to-int cast
error. Ninja finished all 2408 archive actions. Native tool selection alone did
not validate Cargo bindgen's resource-header discovery. The additive ARM recipe
now selects both `CLANG_PATH` and `RUSTY_V8_BINDGEN_RESOURCE_DIR` from the verified
native LLVM compiler, checks builtin header presence, and runs a real libclang
C++ integer/pointer/size-width probe before compiling V8. Its tool/header hashes
and probe-output digest enter the native-toolchain receipt. Offline mock controls
prove early rejection and command/environment selection; they do not prove that
this resolves the failed CI job. That requires actual ARM64 execution.

## Repeatable extracted-package execution

`verify_package_158.py` adds an offline validation command, without upload or a
publisher option. It regenerates the pinned licensed source, packages that
reference with Cargo, and compares the candidate's entire distribution payload,
including Cargo's normalized manifest, before extracting anything. Only matching
bytes are extracted. It then executes the extracted crate's identity, fork-marker,
callback-ordering and timezone contracts with a verified target/variant SDK:

```sh
python3 crates/turbo-dom-v8/scripts/verify_package_158.py \
  --candidate /path/to/turbo-dom-v8-158.0.0.crate \
  --archive /path/to/pinned-upstream-source.tar.gz \
  --sdk-bundle /path/to/reviewed-sdk --target aarch64-apple-darwin \
  --variant default --out /path/to/new-execution-receipt
```

Cargo runs offline, release, one job and one test thread with the explicit SDK
archive/binding/hash environment. Docs/source-only build bypass variables are
removed. Cross-compiling without executing the binaries cannot produce success.
The receipt binds package/payload/generated-tree/SDK/log hashes and lists exactly
the executed contracts. It is scoped to that package and native pair, not Deno,
all browser-env contracts, a complete platform matrix or permanent distribution.
`releaseReady`, `published` and `publicationRouteEnabled` remain false.

Local raw CI logs and downloaded ZIPs are preserved at
`/private/tmp/dom-480-platform-evidence/`; preserve them before cleaning scratch
storage. The canonical original macOS/Linux ARM64 SDKs remain in the V8 oracle
worktree described in `docs/CHROME-UPDATE-ORACLE.md`. Historical README-150,
source/patch bytes, generated-tree identities and publication blocks are unchanged.

## Scoped CI follow-up, without local native builds

The existing registered `ci.yml` workflow now accepts manual boolean
`v8_arm64_only` (default false). When explicitly true on `workflow_dispatch`,
it runs only Linux ARM64 default and simdutf source SDK/fork/browser-env gates.
Job labels and summaries identify partial scope. The other ten job families are
skipped only for that explicit diagnostic; PR, reusable release, tag and ordinary
manual runs retain their full original matrix and gates. Publisher checks and
permissions are unchanged. It reuses the existing exact source-builder and all
fork/doctest/default/host/split/snapshot/Clippy gates, not a reduced smoke suite.

The partial diagnostic remains available on a prepared release ref:

```sh
gh workflow run ci.yml --repo miaskiewicz/turbo-dom --ref release/0.8.10 \
  -f v8_arm64_only=true
```

Record the actual run's `headSha` before accepting any results. A green partial
run is ARM64 evidence only, not full CI or publication approval. Both variants
must pass the new real header preflight, native SDK build and existing runtime
gates. Preserve candidate and native-toolchain artifacts and their original CI
identities. No Linux or Windows native verification is performed locally in this
follow-up; actual remaining platform troubleshooting is assigned to CI/CD.

The first ARM-only follow-up actually ran as
[46486955819](https://github.com/miaskiewicz/turbo-dom/actions/runs/46486955819)
on `df635e56f72b38a1382fec2f57eb83a218c946b9`. Both variants failed in the new
header probe before any native V8 compilation: Chromium's `__config_site`
intentionally leaves `_LIBCPP_HARDENING_MODE` to GN. This probe had omitted that
definition. The follow-up supplies the exact existing default
`_LIBCPP_HARDENING_MODE=_LIBCPP_HARDENING_MODE_EXTENSIVE` from pinned
`build/config/compiler/BUILD.gn`; it does not change or disable native hardening.
A separate parser regression also exposed bindgen's valid unformatted token
spacing. The probe now explicitly disables incidental rustfmt execution and
accepts token whitespace while retaining all three C++ width static assertions
and the exact pointer-width constant. Offline regressions prove those command
and parser fixes; actual corrected ARM source/runtime CI remains required.
