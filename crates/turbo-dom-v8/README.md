# turbo-dom-v8

The 0.8.11 DOM-family update retains this derivative's independent published
version. Later family layout, canvas and raster work does not change this
package's source/ABI or turn historical SDK/decoder receipts into final-family
validation. Canvas capture and trusted touch use the existing V8/renderer graph;
they do not require a new derivative release or a new Fast API. Final family
checks still need exact source and artifact receipts. See the
[family release notes](../../docs/RELEASE-v0.8.11.md).

## Chrome 158 release

`turbo-dom-v8 158.0.0` is published on crates.io. It is generated from
`pins-158.json`, with the patched V8 15.8.62.31 archive and matching Rust bindings.
The eight permanent SDK bundles are assets of
[the SDK release](https://github.com/miaskiewicz/turbo-dom/releases/tag/turbo-dom-v8-158.0.0).
All four verified SDK variables remain mandatory: `RUSTY_V8_ARCHIVE`,
`RUSTY_V8_ARCHIVE_SHA256`, `RUSTY_V8_SRC_BINDING_PATH`, and
`RUSTY_V8_SRC_BINDING_SHA256`. There is no stock/upstream archive fallback.

`scripts/release_sdk_158.py --out DIR --target TARGET --variant default|simdutf`
restores only the pinned permanent bundle and prints those four variables.
Export them before Cargo. `sdk-release-158.json` binds compressed asset hashes,
archive/binding hashes and complete source identity. The maintained matrix is
macOS ARM64, Linux ARM64, Linux x64 and Windows x64, each default/simdutf.

All eight real Cargo package/extracted native contract jobs passed before upload.
The registry job compared their distribution payloads, published the fork, then
fetched the registry crate and compared its source bytes. See the
[publication receipt](../../tools/release/v8-158-published.json) and
[release procedure](../../PUBLISHING.md). The DOM-family product release is a
separate step; a published fork alone does not publish npm or the dependent crates.

[PACKAGING-158.md](PACKAGING-158.md) retains local preparation commands.
[RELEASE-AUDIT-158.md](RELEASE-AUDIT-158.md) describes the historical strictly
offline audit schema; its deliberately false publication flags are not the live
publisher's state. The archived native/platform receipt at `5444d3eb` retains its
original scope and is supplemented by the fresh publication matrix.

## DOM-family 0.8.11 integration

The DOM-family release uses the already published **158.0.0** fork; it does not
bump V8 to 0.8.11. Compared with the historical 150 graph, direct consumers must
adapt upstream callback contracts, including Promise-returning synthetic-module
evaluation, and rebuild against the matching 158 SDK/bindings. Keep one fork in
the graph. Product release notes do not grant permission to relabel an SDK or
modify an existing registry version. The frozen `README-158.md`, source pins and
published package inputs are unchanged by this documentation update. The
[guarded `1b6451543` DOM measurement](../../docs/evidence/dom-conformance-v0.8.11/full-mode-1b6451543/README.md) uses the reviewed native graph on
macOS; it does not extend the published SDK receipts into a full 0.8.11 product
platform, host or consumer certification.

## Historical 150 distribution

The remaining sections describe the historical published 150 fork and its tools.
Their dependency examples, download behavior and `release.py --publish` commands
do **not** apply to the current published 158 fork. Never point those tools at 158.
The historical generator embeds the byte-frozen `README-150.md`, independently
of this active documentation, so its existing generated-tree pins stay exact.

turbo-dom's fork of [rusty_v8](https://github.com/denoland/rusty_v8): crates.io `v8` 150.4.0
(upstream revision `5c15a6995c9bb4bacd3e341b59fff32c909c80bf`) plus a small set of reviewed
Rust-only fixes and additions. It links the **official prebuilt** rusty_v8 v150.4.0 static library and
generated bindings unchanged. The library name stays `v8` (`use v8::...`).

The crate is **generated, not vendored**: this directory holds only pins, patches, tests and
scripts; the crate is written to the gitignored `crate/` and published from the release
workflow.

## Where it sits

```
turbo-dom-v8 ──► turbo-dom-browser-env ──► turbo-test, turbo-surf
      └────────► turbo-surf (its Deno family links the same fork)
```

`links = "rusty_v8"`, so a dependency graph holds at most one `turbo-dom-v8`; consumers require
`~150.4`. Stock `v8` declares no `links` key, so Cargo does not stop it from coexisting with the
fork (both would link a `librusty_v8`): keep stock `v8` out of the graph (`cargo tree -i v8`).
It replaces the `turbo-surf-v8` crates (149.3.0 in turbo-test, 150.4.0 in turbo-surf), which
stay on crates.io untouched. Part of the [turbo-dom](https://github.com/miaskiewicz/turbo-dom)
0.6.0 release (see [docs/CONSOLIDATION.md](../../docs/CONSOLIDATION.md)).

## Install

```toml
[dependencies]
v8 = { package = "turbo-dom-v8", version = "~150.4.2" }
```

MSRV 1.91. Set `RUSTY_V8_ARCHIVE` to a prebuilt `librusty_v8[_simdutf]_release_<target>.a`
(`.lib` on Windows) to skip the download; without it build.rs downloads the upstream
v150.4.0 archive. `V8_FROM_SOURCE` is unsupported (no C++ sources ship).

## Features

Upstream rusty_v8's features, unchanged (CI tests the default build and `simdutf`). The fork
adds no features.

## API

Upstream rusty_v8 150.4.0's API, plus the following additions:

- `pub const FORK_SHOULD_THROW_FIX: bool = true`. Bindings that rely on the fixed interceptor
  accessor assert it at compile time (`const _: () = assert!(v8::FORK_SHOULD_THROW_FIX);`), so
  stock `v8` cannot be substituted silently.
- `PinScope::get_incumbent_context()` (since 150.4.1): HTML's incumbent realm, V8's
  `v8::Isolate::GetIncumbentContext()` (`MessageEvent.source` on cross-realm `postMessage`).

The unreleased 150.4.2 candidate (#504) additionally exposes `Context::detach_global()`,
`ObjectTemplate::set_access_check_callback_and_handler()` and
`Isolate::set_failed_access_check_callback()`, with typed `AccessCheckCallback`,
`FailedAccessCheckCallback` and `AccessType`. `FORK_WINDOW_PROXY` marks this additive
API; it is absent from the published 150.4.1 package. These primitives do not grant
browser navigation permissions: the embedder must enforce origin, sandbox, opener
and lifetime policy around its real WindowProxy identities.

`window-proxy.patch` calls the official SDK's exported C++ members directly, like
`incumbent-context.patch`; no new C++ shim or archive is required. Its private
`repr(C)` handler records mirror `include/v8-template.h` at V8 submodule revision
`ac1e23989121713ca642f6650b34deff7b686896`, including the indexed `index_of` slot
(the Rust public builder omits it). Compile-time offsets and the native
`window_proxy` tests guard that ABI boundary. Itanium and MSVC use their respective
mangled symbols; these methods return void and pass pointer-sized `Local<Value>`
arguments by value on the supported 64-bit targets.

### Native dynamic-code authorization

The candidate also exposes `Isolate::set_modify_code_generation_from_strings_callback()`
and `clear_modify_code_generation_from_strings_callback()` over V8 150's native hook.
The zero-capture Rust callback receives `&mut PinScope`, the actual compilation `Context`,
the uncoerced `Value` source and V8's `is_code_like` hint, and returns
`ModifyCodeGenerationFromStringsResult { codegen_allowed, modified_source }`.
`modified_source: None` retains the original source. V8 uses a replacement only when
compilation is allowed. This preserves intrinsic eval/Function identities and direct eval's
lexical environment; the binding does not wrap them in guest functions.

Registration is isolate-wide. Set `Context::set_allow_generation_from_strings(false)`
on each governed context so V8 consults the hook for strings, and dispatch policy from the
actual context argument. Non-string eval arguments need an allowed result to retain V8's
non-coercing behavior. The callback supplies no eval-versus-Function sink enum. The host owns
policy, TrustedScript branding, document lifetime and bounded reporting; no policy or guest
function handles are retained by the binding.

`Context::set_error_message_for_code_generation_from_strings()` sets V8's context-wide
EvalError description for native denial. Native controls additionally verify that a callback's
pending TypeError survives a denied result, and that execution termination is not cleared.
The adapter creates a `CallbackScope` and never cancels termination or catches exceptions.

`code-generation.patch` calls the official SDK's exported setter and error-message member
without changing the archive. Its private result mirrors the public
`ModifyCodeGenerationFromStringsResult` layout (bool plus nullable `MaybeLocal<String>`).
System V x64 and AArch64 return that aggregate in registers; Windows x64 uses a hidden first
result buffer and returns that buffer address in RAX. Windows AArch64 also returns it in registers. The native `code_generation`
tests run the real callback boundary, lexical identity, per-context dispatch, replacement,
errors, termination and retired-context collection; the existing platform CI matrix must
pass before a candidate is integrated.

### Fork delta

| change | where | why |
|---|---|---|
| Interceptor `ShouldThrowOnError` | `src/function.rs` | Upstream `PropertyCallbackArguments::should_throw_on_error` reads the mode through a `PropertyCallbackInfo<Value>` wrapper that V8 folds to `false`. The fork records whether the callback type carries the slot (setter/definer: `()`, deleter: `Boolean`), reads the Smi after the holder slot and resolves the inferred mode through V8's exported `v8::internal::ShouldThrowOnError(Isolate*)`. Strict-mode `[[Set]]`/`[[Delete]]` and `Object.defineProperty` now report `true`, as in Chrome. |
| Isolate weak teardown | `src/isolate.rs` | Upstream invalidates its `IsolateHandle` before dropping native isolate/context slots, so a `Weak` destructor skips V8's global-handle reset while its callback data can already be freed. The handle now stays live through slot and finalizer cleanup and is invalidated immediately before V8 disposal. |
| `UPSTREAM_V8_VERSION` | `build.rs` | The prebuilt archive URL and the `RUSTY_V8_MIRROR` binding URL use `const UPSTREAM_V8_VERSION: &str = "150.4.0"` instead of `CARGO_PKG_VERSION`, so fork patch releases (150.4.x) keep downloading the upstream v150.4.0 SDK. A `build.rs` unit test (`cargo test --test build`) asserts it equals the manifest's pinned `upstream-version`. |
| Fork marker | `src/lib.rs` | `pub const FORK_SHOULD_THROW_FIX: bool = true;` Bindings that rely on the accessor write `const _: () = assert!(v8::FORK_SHOULD_THROW_FIX);` so a stock `v8` cannot be substituted silently. |
| Incumbent context | `src/scope.rs`, `src/scope/raw.rs` | `incumbent-context.patch` (turbo-dom#367, turbo-surf#90): the prebuilt binding has no `GetIncumbentContext` wrapper, so `get_incumbent_context()` calls V8's exported member function by its mangled name. It returns the class `Local<Context>`: in a register on Itanium (Linux, macOS), through a hidden result buffer passed after `this` on MSVC (Windows), so the Windows declaration takes that buffer. |
| Native dynamic-code authorization | `src/code_generation.rs`, `src/lib.rs` | `code-generation.patch` adds the isolate callback, a safe scoped Rust adapter and native context denial messages over the unchanged V8 150 SDK. |
| Native WindowProxy primitives | `src/context.rs`, `src/template.rs`, `src/function.rs`, `src/isolate.rs` | `window-proxy.patch` adds native global detachment and access-check/failed-access callbacks over the unchanged SDK, with explicit public-header layout mirrors and per-platform member symbols. |
| Lint allows | `src/lib.rs` | `#![allow(warnings, clippy::all, clippy::pedantic)]`: upstream code is kept as-is, so consumers' lint gates do not apply to it. |
| Release teardown tests | `tests/test_api.rs` | turbo-surf's reviewed `v8-teardown-tests.patch`: corrects upstream's contradictory slot-liveness assertion and adds weak-slot retirement controls. `test_api` is not a test target here (it needs `icudtl.dat`), so these run only in turbo-surf; `release_v8_teardown.rs` carries the same retirement controls. |
| Lib test init | `src/array_buffer.rs` (test only) | Upstream's `test_default_allocator` initialized V8 itself, so whichever other lib test initialized second panicked; it now shares the crate's `Once`. |
| Doc examples | `src/scope.rs` (docs only) | `doctests.patch` (turbo-dom#182): upstream never runs its doctests and 6 of the 12 in `scope.rs` do not compile (duplicate `Object` import, no `isolate` in scope, `Number::new(scope, 42)`, a `;` dropping a return value). They now set up V8 (hidden `#` lines) and run; `cargo test --doc` is a CI step. |
| Manifest | `Cargo.toml` | Renamed `turbo-dom-v8`; `links = "rusty_v8"`; `rust-version = "1.91"`; `LICENSE` kept in the package; repository/description name the fork; `[package.metadata.turbo-dom-v8]` records the upstream package, version, revision and repository; the `test_api`, `test_cppgc` (need `third_party/icu/common/icudtl.dat`, not shipped) and `test_ui` (trybuild) targets and their only dev-dependencies (`align-data`, `rustversion`, `trybuild`) removed; explicit `[[test]]` targets for our tests (upstream sets `autotests = false`). `Cargo.toml.orig`, `Cargo.lock`, `.cargo_vcs_info.json` and `rust-toolchain.toml` are dropped. |
| Regression tests | `tests/` | `interceptor_should_throw.rs` (4 tests: setters, definers, deleters, getters), `release_v8_teardown.rs` (2), `weak_teardown.rs` (1), `fork_marker.rs` (1), `incumbent_context.rs` (1), `window_proxy.rs` (3). On stock function.rs three interceptor tests fail. |

## Generate

Generation has three checked stages:

1. **Upstream archive**: `v8-150.4.0.crate` from static.crates.io (sha256 `42a978ff…`),
   taken from `--archive PATH`, else Cargo's registry cache, else fetched with
   `--download` into `.download/`. Only its Rust subset is extracted (root files plus
   `src gen tools tests benches examples`; 186 files, no C++ trees); the stock function.rs
   and isolate.rs hashes are verified.
2. **Reviewed fixes**: `patches/rusty-v8-150.patch`, moved verbatim from turbo-surf's
   `rust/vendor/rusty-v8-150.patch` (b1de4eb). The resulting 187-file tree, including
   function.rs `b12f0237…`, isolate.rs `4eb4214b…` and LICENSE, is pinned; it is
   byte-identical to the tree turbo-surf vendored at that commit (`--compare DIR` checks this
   against such a tree).
3. **turbo-dom deltas**: the remaining patches, the manifest transform, reserved-file
   removal, our tests and rustfmt.toml; the resulting tree is pinned.

```sh
python3 crates/turbo-dom-v8/scripts/generate.py --download --write   # -> crates/turbo-dom-v8/crate/
python3 crates/turbo-dom-v8/scripts/generate.py --download --check   # regenerate; compare with pins
python3 crates/turbo-dom-v8/scripts/generate.py --verify DIR         # hash-check a generated crate
python3 -m unittest discover -s crates/turbo-dom-v8/scripts -p 'test_*.py'
```

After reviewing a change to `patches/`, `tests/`, this README (shipped as the package README,
relative links made absolute) or the generator, accept it with
`generate.py --write --update-pins`.

## Testing

The generated crate is standalone (the root workspace excludes `crates/turbo-dom-v8`). Use one
target directory per archive variant:

```sh
cd crates/turbo-dom-v8/crate
RUSTY_V8_ARCHIVE=.../librusty_v8_release_<target>.a CARGO_TARGET_DIR=target-default \
  cargo nextest run --all-targets
RUSTY_V8_ARCHIVE=.../librusty_v8_simdutf_release_<target>.a CARGO_TARGET_DIR=target-simdutf \
  cargo nextest run --all-targets --features simdutf
cargo test --doc                                                   # doctests (nextest skips them)
cargo test --test interceptor_should_throw -- --list --ignored   # 0 tests
nm <target>/debug/deps/interceptor_should_throw-* | grep _ZN2v88internal18ShouldThrowOnErrorEPNS0_7IsolateE
```

Run the suite with cargo-nextest, as upstream rusty_v8's CI does: each test gets its own
process. Upstream's tests (slots.rs and others) are not safe to share one process, and a
plain parallel `cargo test` aborts now and then (libc++ hardening `vector[] index out of
bounds`, SIGSEGV) on the unpatched upstream 150.4.0 crate as well.

Without `RUSTY_V8_ARCHIVE`, build.rs downloads the upstream v150.4.0 archive as upstream
does. `V8_FROM_SOURCE` is unsupported: the crate ships no C++ sources.

## Gates

- CI job `v8 + browser-env` (`.github/workflows/ci.yml`): regenerates the crate, checks it
  against `pins.json`, runs the suite with cargo-nextest plus `cargo test --doc`, on linux
  x64/arm64 and windows x64 × default/simdutf (macOS arm64 added in the release run), then
  builds and tests turbo-dom-browser-env against it.
- `guards`: generator and release-script self-tests; `generate.py --check`.
- No tarpaulin floor: the fork delta is covered by its regression tests above (the upstream
  code is not ours). Complexity checks never scan the generated `crate/` (not tracked by git).

## Pre-publish candidates and release

`scripts/push-candidate.sh` commits the verified `crate/` to the orphan branch
`consolidation/turbo-dom-v8-candidate`; consumer PRs use
`turbo-dom-v8 = { git = "https://github.com/miaskiewicz/turbo-dom", rev = "<sha>" }` under
`[patch.crates-io]` until the crate is on crates.io.

`scripts/release.py --out DIR` packages and checks the crate; with `--publish` (only on a
`v<turbo-dom version>` tag of miaskiewicz/turbo-dom) it publishes `turbo-dom-v8 150.4.2` once.
An existing 150.4.2 must match the fresh package apart from Cargo's lock/VCS records, and then
nothing is uploaded. It publishes first in the chain ([PUBLISHING.md](../../PUBLISHING.md)).
A fork-only change bumps the patch version in `pins.json`; `UPSTREAM_V8_VERSION` keeps the
SDK download at 150.4.0.

## Links

- [turbo-dom-browser-env](../turbo-dom-browser-env/README.md) — the main consumer
- [docs/CONSOLIDATION.md](../../docs/CONSOLIDATION.md) — crate map, dependency graph, publish order
- [PUBLISHING.md](../../PUBLISHING.md) · [CHANGELOG.md](../../CHANGELOG.md)

License: MIT (upstream rusty_v8 license kept in the package).
