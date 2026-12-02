# Chrome 158 V8 source and SDK candidate

The macOS arm64 candidate targets the official desktop Stable Chrome
158.0.8127.88. Chromium's immutable DEPS for that release points to V8
`b601a2347f005e8bfadd32f285df97ffba5cf1bd` (15.8.62.31). The
unpublished upstream rusty_v8 158.0.0 source is pinned at
`548adfd54db42c670e0f3fd42211c3af109c0a73`; its V8 submodule is
15.8.62.23, so that submodule alone is not the Chrome Stable engine.

The standalone V8 checkout follows V8's own DEPS for ICU,
`2a51536dfb3b448bdf3dae70c782ea2879c90904`. Chromium
158.0.8127.88's top-level DEPS overrides ICU to
`c670d124c9b6aa92c0b492cf543808300e0e6103`. The source SDK therefore
uses the exact Chrome V8 revision but not Chrome's exact ICU revision. Date
and Intl behavior must be compared against the actual Chrome oracle; source
identity alone cannot establish their parity.

`pins-158.json` records the source archive, its extracted tree, the Chrome
revision, the four Deno V8 commits rebased onto Chrome, the timezone native
patch, the Rust binding patches, and the generated crate tree. Generate and
verify the Rust crate with:

```sh
python3 crates/turbo-dom-v8/scripts/generate_158.py --download --write
python3 crates/turbo-dom-v8/scripts/generate_158.py --check
```

The generated crate lives under gitignored `crate/`. It
contains Rust bindings and tests, not native V8. Build a matching native SDK
from the pinned Chrome revision plus the reviewed Deno and timezone patches.
Apply both Rust binding patches to the **source-build checkout** as well as the
generated crate: `src/binding.cc` in each must hash identically before Ninja
builds the archive. The timezone setter crosses that C++ shim, so the official rusty_v8 150 archive
and any unpatched 158 archive cannot satisfy this fork. Supply the rebuilt
archive with `RUSTY_V8_ARCHIVE`, its digest with `RUSTY_V8_ARCHIVE_SHA256`,
the matching generated binding with `RUSTY_V8_SRC_BINDING_PATH`, and its digest
with `RUSTY_V8_SRC_BINDING_SHA256`. The build script verifies both digests and
refuses the upstream prebuilt fallback. Verify runtime identity before using the
SDK in a consumer. Never label an older archive as 158.
On macOS or Linux, `scripts/test_158_sdk_policy.sh GN_OUT` checks that missing,
empty and mismatched SDK hashes are rejected and runs the timezone regression
against the supplied archive and binding. Verify the supplied artifacts against
their independently recorded pins before running that policy test.

For the local macOS arm64 source build, Chromium GN uses `-j 1` Ninja and
Command Line Tools 27.2 (`/Library/Developer/CommandLineTools/SDKs/MacOSX.sdk`),
Apple clang 21.0.0. The host has no Xcode application or `python` command.
`patches/clt-mac-build.patch` adapts Chromium's SDK discovery to the actual
CLT location; the build PATH adds a local `python` link to the installed
`python3`. These are host build accommodations, separate from the V8 engine
patch. Preserve the failed GN logs and record the final SDK artifact hash,
target triple, and runtime `v8::V8::get_version()` before acceptance.

The 2026-11-28 macOS arm64 source build used Cargo release, `NUM_JOBS=1`,
`CARGO_BUILD_JOBS=1`, and Ninja `-j 1`. It completed in 73m 23s. A second
explicit Ninja invocation reported `no work to do`. The 151 MiB
`obj/librusty_v8.a` SHA256 is
`c0fb08bd40b347ae58583c420193c9a1ef990221c58592d53b796fd2584d1665`;
the generated `src_binding.rs` SHA256 is
`d9bd6f77bfcfc6910c68c13c6894b55c4f11773888a4fd786045a6de1fa055c0`.
`nm` found `_v8__Isolate__SetTimeZoneOverride` in the archive. The linked
runtime reports `15.8.62.31-rusty` (V8 15.8.62.31 plus rusty_v8's embedder
suffix). These hashes are recorded in `pins-158.json`; verify local build
output with `generate_158.py --native-source SOURCE --mac-sdk GN_OUT --check`.

For a fresh checkout, run `generate_158.py --download --write` before any
root Cargo command, including `cargo metadata`; the root `[patch]` points to
the generated, gitignored crate. `scripts/build_158_sdk.sh SOURCE TARGET
[default|simdutf]` clones the pinned rusty_v8 commit, prepares the exact
Chrome/Deno/timezone source tree and native binding shim, then builds and
prints the archive/binding paths and archive hash for the caller to export.
CI calls this script per native target and variant. The source preparation
script verifies immutable tree, patch, ICU, and C++ binding hashes. On macOS,
the build script creates a temporary `python` shim when only `python3` is
available and removes it on exit.

The macOS arm64 default and `simdutf` SDKs have recorded successful builds
and fork runtime gates. Verify the latter with `--mac-sdk-variant simdutf`
and its own GN output directory. Its 55 fork tests passed. The browser-env
library suite also passed against that exact archive and binding with
`cargo +stable test -p turbo-dom-browser-env --lib --features v8/simdutf -j 1`:
853 passed, six ignored; log SHA256
`8acbb6884b750533b02a28112f3bec3033abee227303b21bd2c675fe198244f3`.
With `v8/simdutf,host-internals,test-support`, the library suite passed 905
tests with six ignored, both with the ordinary installation path and with
`TURBO_DOM_SNAPSHOT_PATH=1`. Their respective log SHA256 values are
`fc247ae238ba19039640d8920cff2e21a526f7017230c3aa82c1606d4d916c55` and
`0d91f68510e30976aac71d50996264cf6152522e5eddbbbfc93ed36f815dbf73`.
The same suite with `TURBO_DOM_ATTACH_PATH=1` passed 905 tests with six ignored;
its log SHA256 is `3eb7f8207b4a07aed52358928c8aee659d336c157408e0631336f7f8c657e46d`.
In this fork `simdutf` is a deprecated compatibility feature with no feature
gating: simdutf is always built in. The two independently built C++ archives
have identical hashes; the generated Rust bindings have distinct recorded
hashes. Preserve and verify each binding with its own build receipt.
The isolated turbo-test release graph was rebuilt with this archive and binding;
the resulting binary SHA256 `239b0cad1b93a04e669e3b0c7af3f77ae0fd048fc79094e31c30fe488cbcd82f`
is identical to the binary that passed the full payroll and UI design suites
recorded in `tools/parity/evidence/fast-api-300-feasibility.md`. The rebuild
log SHA256 is `59c6fa925814a48fe1a73b75d521c5965ecfd4116fb00d9e553f3ec6130b3d03`.
Other downstream consumer gates remain separate. Linux x64 and Windows x64
still require source builds and runtime gates; Linux arm64 browser-env and
downstream gates remain open. The CI matrix attempts those source builds and fails
on missing toolchains or mismatched artifacts; no 150 or upstream prebuilt SDK
is substituted. The standalone V8 DEPS ICU commit differs from Chromium's
top-level ICU override, so Date/Intl parity still needs the actual Chrome
oracle controls.

Linux arm64 preparation on 2026-11-28 found that the pinned V8 DEPS Rust and
libclang packages resolve to Linux x86-64, including an x86-64 `libclang.so`.
For a native arm64 investigation, Clang 22.1.8, libclang and matching Python
bindings were installed from LLVM's signed Debian repository in an isolated
container. V8's `clang_bootstrap.bootstrap_native` loaded
`/usr/lib/llvm-22/lib/libclang.so` with bindings from
`/usr/lib/python3/dist-packages`, and `clang.cindex.Index.create()` succeeded.
GN generated 917 targets with `--fail-on-unused-args` using `host_cpu` and
`target_cpu` set to `arm64`, `clang_base_path="/usr/lib/llvm-22"`,
`clang_version="22"`, `v8_metagen_libclang_so="/usr/lib/llvm-22/lib/libclang.so"`
and `v8_metagen_libclang_bindings_dir="/usr/lib/python3/dist-packages"`.
Without the version override GN selected Chromium's default version 24. A
temporary `python` link to `python3` was needed for GN. V8 compilation and
runtime tests with this compiler were not part of that preliminary check. Preserve the pinned upstream
archives and use the explicit native-libclang GN options when investigating;
do not relabel the x86-64 binaries as arm64 artifacts.
The `rusty_v8` Ninja graph subsequently passed a no-execution dry run of 2,476
steps after installing `llvm-22` and `libclang-rt-22-dev` and linking GN's
expected `lib/clang/22/lib/aarch64-unknown-linux-gnu/libclang_rt.builtins.a`
to Debian's native `lib/linux/libclang_rt.builtins-aarch64.a`. This verifies
dependency paths only; it does not execute the compiler or validate the SDK.
The subsequent Linux build used the preserved
`.download/linux-arm64-tools/Dockerfile` and local image
`turbo-dom-v8-158-linux-arm64-builder:local`, upgraded to native LLVM 24 after
LLVM 22 rejected Chromium's sanitizer flags. Its separate source copy has a
one-line `build/rust/std/BUILD.gn` workaround for an empty custom-toolchain
revision argument; the pinned V8 and ICU trees remain clean. The exact workaround
is preserved in `.evidence/chrome158/linux-arm64-build-gn.patch` (SHA256
`2e0bb36b7dcfe18f5ac37bb9c2155d702fe41a03c7195693dfee3501e1a5befb`). GN uses the native
Rust 1.99 sysroot, native bindgen 0.72, LLVM 24 libclang and matching Python
bindings, with `RUSTC_BOOTSTRAP=1`, `NUM_JOBS=1`, `CARGO_BUILD_JOBS=1`, and
`added_rust_stdlib_libs=["addr2line","gimli","miniz_oxide","adler2"]` for the
native Rust 1.99 sysroot.
The source, tool cache and Cargo cache are host bind mounts under `.download/`;
raw attempt logs are under `.evidence/chrome158/linux-arm64-*`. The resulting
archive SHA256 is `773d3cf48c615ca0ce48a1154cc245fb037993b6a85e335a92e2e11e15c55946`,
and the binding SHA256 is `b8155c3f25a1d6ff3dc8f4625db5872f21240bd38552143db0072615d7a5a149`.
The runtime reported `15.8.62.31-rusty`; the identity, callback and timezone
smoke tests passed 4/4, and the fork `cargo nextest run --release --all-targets`
passed 55/55. The fork suite log SHA256 is
`683af6fd16689b5e6d4b98afe85ca0634a04ece608b73ded8eaf54f56057d189`.
The browser environment library suite with `host-internals,test-support` then
passed 913 tests with six ignored against this exact SDK (953.24 seconds); the
retained `.evidence/chrome158/linux-arm64-browser-env.log` SHA256 is
`049db42f3023a284ebf0711bb5ce6fd1b705961b55d83089e3bd4c640a72751e`.
Linux downstream consumer and release distribution gates remain separate.

## Linux CI native toolchain routing

Run `scripts/install_linux_158_prerequisites.sh` on Ubuntu before the source
build. All Linux jobs require `pkg-config` and `libglib2.0-dev`, including the
browser-env coverage SDK job. On native Ubuntu 24.04 ARM64, the installer verifies
the LLVM repository signing-key fingerprint, installs native LLVM 24, libclang
and its Python bindings, and builds locked bindgen-cli 0.72.0 with one Cargo job.
It exports `TURBO_V8_NATIVE_BINDGEN_ROOT` through `GITHUB_ENV`.

The source builder routes ARM64 GN to that compiler, the native Rust 1.99.0
sysroot and native bindgen, matching the successful canonical ARM64 build.
This SDK-only Rust selection does not change the root Cargo toolchain. It checks ELF machine identity before executing
rustc/clang/bindgen/rustfmt or loading libclang. The real nonempty `rustc_version`
GN argument avoids the earlier local `build/rust/std/BUILD.gn` workaround; no
V8, ICU or build checkout patch is needed. Standard-library additions/removals
are derived from the actual native sysroot against the pinned GN declarations,
including Rust's transitive std archive dependencies. `RUSTC_BOOTSTRAP=1` allows
the pinned Chromium Rust allocator sources to use their required internal
features with that native compiler.

`TARGET/native-toolchain-158.json` records full compiler versions, sysroot,
native and inherited GN arguments and SHA-256 of the selected compiler,
linker, archiver, libclang, compiler-rt builtins, Python clang modules and Rust
stdlib artifacts. CI also preserves GN's final `args.gn`. LLVM packages come
from the authenticated rolling repository; the receipt identifies installed
bytes, rather than promising a stable package rebuild from a version label. This receipt describes a source-build toolchain, not an accepted SDK;
archive/binding hash verification, clean pinned V8/ICU source validation and
runtime gates are still mandatory. CI SDK rebuild/runtime acceptance remains
pending for this recipe revision. No x86-64 tool is relabeled or substituted
for a native ARM64 compiler.

CI preserves each newly built archive, its matching `src_binding.rs`, GN's
`args.gn`, full source pins and available native-toolchain receipt in a separate
14-day candidate artifact per target/variant (and for browser-env coverage).
`candidate_sdk_158.py` checks the source-build output digests before copying,
checks copied bytes again, and records the repository commit and file hashes.
Its manifest explicitly says runtime acceptance is not established and nothing
has been published. Subsequent runtime jobs determine acceptance; downloading
a candidate does not add a reviewed pin, a distribution URL or a release.

## Accepted ARM64 CI SDK candidates

[ARM-only run 46495582726](https://github.com/miaskiewicz/turbo-dom/actions/runs/46495582726)
completed successfully on source `7a6b7b16e8ddd205fee18da285fe3514b284d148`.
Both native source builds, missing/mismatched SDK rejection controls, fork tests,
doctests, and browser-environment default, host-internals, split-install and
startup-snapshot gates passed; the default job also passed Clippy. The SIMD job
was `142119495937`; default was `142119496552`. This is actual ARM source/runtime
proof, not acceptance of subsequent DOM feature changes.

The active default and SIMD pins now reference their separate candidate artifacts
`15435765548` and `15434922496`. Both produced archive SHA-256
`99138436b9165270589baaead371bd020486e0301354258b7ff3c8737231f572`
and binding SHA-256
`578664df9b6ff434b4d7fddcaeebb2ab1a9aa5a6ff64da101814025480941632`.
Their ZIPs and native-toolchain receipts remain distinct. The candidates expire
on December 14, 2026; finite CI reuse fails closed after expiry. Exact job steps,
original member hashes, ZIP/log hashes and the preceding local default SDK proof
are preserved in
[`v8-158-arm64-sdk-ci.json`](../../tools/parity/evidence/v8-158-arm64-sdk-ci.json).
The original candidate manifests correctly record their build-time acceptance as
false; completed runtime acceptance is established by the separate successful
job records, without rewriting the candidate bytes.

Together with the previously accepted macOS ARM64 local builds and Linux/Windows
x64 CI variants, all eight supported SDK pairs now have native runtime evidence.
The next combined-graph CI must still verify the current DOM sources and the
actual extracted package using these reviewed artifacts. This SDK pin update
changes neither the V8 source/patch/generated identity nor the blocked publisher,
and does not establish a permanent SDK distribution route or publish a package.


## Linux x64 Ubuntu 22.04 ABI recovery

The original permanent x64 SDK selected newer libc headers and fails to link on
Ubuntu22.04. It remains immutable; do not alias missing C23 symbols or raise the
consumer's GLIBC2.35 ceiling. A corrected delivery revision is not accepted until
actual22.04 linked/extracted consumers and the final ELF guard pass.

The first22.04 recovery built all2395 C++ steps but failed in Cargo bindgen:
LIBCLANG_PATH was unset and the old distro libclang could not parse current
libc++ headers. Use install_linux_x64_bindgen_158.sh after the shared Linux
prerequisites. It selects the signed LLVM21 Jammy packages and bindgen0.72.0,
writing explicit compiler/library/resource paths to GITHUB_ENV for the next step.
Before GN, native_linux_x64_bindgen_158.py checks tool identities and executes a
real libc++ header/pointer-width bindgen smoke with that selected libclang.
Chromium's C++ compiler, V8 source/patches and use_sysroot=false policy are unchanged.
The recovery workflow retains the raw static archive, bindgen arguments and logs
even if binding generation fails. No package/version or old release asset is
changed by running this candidate-only workflow.
