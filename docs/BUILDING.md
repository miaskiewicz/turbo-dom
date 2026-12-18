# Building and contributing

`mise.toml` selects Node 24 for local development and Rust 1.98.0.
CI uses Rust 1.98.0 but selects Node per job: the base JavaScript tests and
parser/CSS N-API builds use Node 22; the JavaScript complexity job uses Node 24.
Use Node 22 when reproducing the base JavaScript CI gate.

The npm package declares Node 18+ in `package.json`; a test runner's own Node
requirement also applies. This engine range does not imply every optional native
host is available on every Node version. Optional Promise and HTMLCollection
jobs use exactly Node 26.11.0 / ABI147, with matching headers and admitted build
flags. The Promise inventory lists Linux x64 GNU, Linux arm64 GNU, macOS arm64
and Windows x64; the collection inventory admits only macOS arm64. These are
separate from the parser/CSS N-API matrix, and an inventory entry or configured
CI job is not proof of a completed platform run. See the [Promise host](../native-promise/README.md)
and [collection host](../native-collections/README.md) for capability and fallback limits.

Rust MSRV is 1.89 for DOM/layout/raster and 1.91 for browser-env/V8.

## npm artifacts and tests

```sh
npm install
python3 scripts/prepare-generated.py --download
npm run build
npm run build:css
npm run check:css:host
npm run test:cov
npm run test:vitest
npm run test:jest
npm run conformance
```

`test:cov` requires 100% lines, 100% functions, and 97.3% branches. Its wrapper
checks Node's emitted coverage counts exactly: some Node versions truncate
fractional CLI thresholds. Missing reports or reports with no included source
files fail the gate.

Parser native/WASM and CSS native/WASM payloads are distinct. Rebuilding the
parser alone does not prepare the CSS backend. Generated WASM package versions,
compiled native versions and the JS loader's expected CSS version must agree.
The complete multi-platform artifact checker is `npm run check:artifacts`; a
local Mac-only payload does not satisfy it.

Clean Cargo checkouts need generated derivative sources. `prepare-generated.py`
checks pinned source bytes; it does not build/select a V8 SDK. Browser-env needs
all four explicit matching inputs: `RUSTY_V8_ARCHIVE`,
`RUSTY_V8_ARCHIVE_SHA256`, `RUSTY_V8_SRC_BINDING_PATH`, and
`RUSTY_V8_SRC_BINDING_SHA256`. See the
[158 SDK runbook](../crates/turbo-dom-v8/PACKAGING-158.md). No incompatible
upstream download fallback is allowed. The pinned tiny-skia derivative and
published stock tiny-skia are distinct Rust types; see its
[build guide](../crates/turbo-dom-tiny-skia/README.md).

## Feature flags


| crate | feature | default | effect |
|---|---|---|---|
| `turbo-dom-layout` | `bundled-fonts` | on | embeds OFL faces (Inter/Roboto, Liberation Serif/PT Serif, Fira Code/IBM Plex Mono) so a document lays out with no caller fonts |
| | `hyphenation` | on | `hyphens: auto` for English (`en` / `en-*`, not en-GB) with the embedded en-US TeX patterns (~90 KB); off, `auto` acts as `manual` |
| | `hyphenation-languages` | on | `hyphens: auto` in every other language Chrome 156 on macOS hyphenates (en-GB, ca, cs, da, de, el, es, fi, fr, hr, hu, it, nb / no, nl, pl, pt, ro, ru, sk, sv, uk) with the TeX patterns (~3 MB, all of the `hyphenation` crate's); implies `hyphenation` |
| | `svg` | off | routes `image/svg+xml` through the SVG rasterizer in the image pipeline (implies `svg-rasterize`) |
| | `svg-rasterize` | off | the shared resvg rasterizer only (`svg::rasterize`) |
| | `serde` | off | `Serialize` for the CSSOM-View metrics records |
| | `perf` | off | hot-path instrumentation counters |
| | `test-support` | off | font fixtures and test literals for downstream tests; never in production |
| `turbo-dom-raster` | `avif` | off | AVIF pixels (pure-Rust rav1d, via the `turbo-dom-rav1d` fork) |
| | `jxl` | off | JPEG XL pixels (jxl-oxide) |
| | `gpu-metal` | off | wgpu (Metal) canvas and WebGL rasterization, falling back to the CPU path on any GPU failure |
| | `coretext` | off | macOS only: canvas text through CoreText (inert elsewhere) |
| `turbo-dom-browser-env` | `host-internals` | off | doc-hidden host access to native documents (turbo-surf) |
| | `test-support` | off | probe, control and case constants for embedders' Chrome-parity tests |
| | `native-sdk-frame-read` | off | reads the interceptor's should-throw mode from the V8 frame, for native SDKs without the fork fix |
| | `fast-api-profile` | off | test-only native callback timing |
| | `native-entry-profile` | off | host-only opt-in callback entry counts |
| `turbo-dom-parser` (npm) | `napi-bind` / `wasm-bind` / `wasm-runtime` | `napi-bind` | the native addon, the WASM parser and the WASM DOM-runtime spike |

`turbo-dom` offers opt-in `computed-style-grammar` for the shared CSS property
grammar used by the optional npm Rust CSS backend. Its DOM/parser defaults keep
that dependency disabled. `turbo-dom-v8` forwards upstream rusty_v8's features
(for example `simdutf`).


## Native crate checks

Use the per-crate commands and unchanged floors in [the agent guide](AGENTS.md)
and the complete [publishing checklist](../PUBLISHING.md). Tests are deterministic;
font controls use repository fixtures rather than caller-installed fonts.

```sh
cargo test -p turbo-dom
cargo test -p turbo-dom-layout
cargo test -p turbo-dom-raster
cargo test -p turbo-dom-browser-env --features host-internals,test-support
npm run complexity:rust
npm run complexity:js
python3 scripts/check-versions.py
```

Use the CI-pinned formatter: `cargo +1.98.0 fmt --all --check`. For an edited
file, preserve its crate edition (browser-env uses Rust 2021); a Rust 2024
format pass is not equivalent. Do not reformat generated derivatives. Never
bypass the normal pre-commit hook, reduce coverage floors, raise complexity
limits or exclude a failing behavior to make a gate pass.

## CI and release status

Current 0.8.11 work is local only: do not open a PR or start remote CI without
separate owner authorization. The command below documents the later authorized
phase, not a step to execute during local preparation. Final source-matched
battery, platform and distribution checks remain pending.

Branch pushes without a PR do not start ordinary PR CI. Manual validation is
available on a ref containing `workflow_dispatch`, without opening a PR:

```sh
gh workflow run ci.yml --repo miaskiewicz/turbo-dom --ref release/0.8.11 \
  -f darwin=true -f raster_only=false -f v8_arm64_only=false
```

The command above includes the full native matrix: Linux x64/ARM64, Windows x64
and macOS arm64, each default/simdutf. Default PR CI omits macOS. A new push to
a ready PR starts PR CI; wait for its exact-head checks before merging. Mutation
testing lives in `mutation-sweep.yml` and is not included in ordinary CI. See the workflow for exact scopes and the
[recorded V8 acceptance](../tools/parity/evidence/v8-158-final-native-package-ci.md).
Those frozen receipts do not certify every later source revision. Permanent SDK delivery is now available through the pinned release helper; final
exact-source gates and registry verification remain release gates.
A `v*` tag triggers publishing machinery; never push one without release approval.
