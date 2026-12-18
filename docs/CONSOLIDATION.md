# turbo-dom consolidation (0.6.0 history; v0.8.11 development)

turbo-html2pdf, turbo-test and turbo-surf used to carry their own copies of the browser
engine pieces they share: a rusty_v8 fork (`turbo-surf-v8`, vendored twice), turbo-test's
rtdom <-> V8 binding (vendored into turbo-surf by a copy script), html2pdf's layout engine
(re-implemented as a copier in turbo-surf), turbo-surf's raster tier and two selector
engines. Since 0.6.0 they live once, here, as five published crates with library APIs;
the published consumers depend on them through crates.io. The v0.8.11 development
graph additionally uses a generated, independently versioned raster implementation
dependency. Product manifests are at 0.8.11; their publication follows the gated tag workflow
and registry verification described below. `turbo-dom-v8` 158.0.0 and its SDK
graph are already published.

Governing rule: every step was behaviour-preserving (consumer corpora byte-identical,
proven by the parity harness below) with exactly two approved exceptions, both "match
what Chrome does": the one Chrome 156-correct selector engine (S3), and turbo-surf static
rendering of `t:*` as unknown inline elements (S2/S4). The bug-fix rounds after the
moves (P5b, D1-D5) changed outputs only where a Chrome 156 control said so; each such change
is declared in `tools/parity/expected/` and listed in [CHANGELOG.md](../CHANGELOG.md) 0.6.0;
0.7.0's Chrome-parity changes follow the same rule (checkpoint `b-0.7.0`).

## Crate map

DOM-family versions below name current manifest targets, not a 0.8.11 registry
publication receipt. The derivative packages retain their independent versions.

| crate | version | MSRV | contents | origin |
|---|---|---|---|---|
| [`turbo-dom`](../crates/turbo-dom) | 0.8.11 | 1.89 | pure-Rust DOM (`rtdom::Tree`), the ONE selector engine (`query*.rs`, `parse_for_cascade`/`match_for_cascade`/`parse_for_supports` over a `Navigator`), CSSOM, `rtdom::cascade`, `rtdom::css_values`, `Tree::parse_with` | this repository |
| [`turbo-dom-v8`](../crates/turbo-dom-v8) | 158.0.0 (published) | 1.91 | Chrome 158 / V8 15.8.62.31 fork with retained access, incumbent-context, teardown, callback and timezone contracts; generated, never committed | licensed source and reviewed patches in `pins-158.json` |
| [`turbo-dom-layout`](../crates/turbo-dom-layout) | 0.8.11 | 1.89 | style cascade, box generation, block/inline/flex/grid/table layout, fonts, image sizing, layout snapshots, `layout_html`; `style::TreeView` (html2pdf mode), `live` (surf mode), `cssom_view` | turbo-html2pdf-core 0.3.9 layout half (S1), turbo-surf CSSOM-View modules (S4) |
| [`turbo-dom-raster`](../crates/turbo-dom-raster) | 0.8.11 | 1.89 | synthetic screenshots (PNG/SVG painters), canvas op-log replay, `gpu-metal` WebGL replay | turbo-surf-raster 0.5.5 (S1) |
| [`turbo-dom-browser-env`](../crates/turbo-dom-browser-env) | 0.8.11 | 1.91 | the rtdom <-> V8 browser binding (window, document, CSSOM, forms, events, …) + JS bootstrap + production JSON; features `host-internals`, `test-support`, `native-sdk-frame-read`; Chrome controls and their collectors | turbo-test 0.4.8 `src/` (S0), collectors from turbo-test (S5) |
| [`turbo-dom-tiny-skia`](../crates/turbo-dom-tiny-skia) | 0.11.4 (published derivative) | verified with 1.89 | canonical-window and sparse-source raster implementation; upstream resvg retains stock tiny-skia | checksum-pinned tiny-skia archive, BSD license and maintained patches |
| [`turbo-dom-rav1d`](../crates/turbo-dom-rav1d) | 1.1.0 (published derivative) | independent decoder | unwind-capable AV1 decoder for optional raster AVIF support | checksum-pinned rav1d archive and reviewed transforms |
| npm `@miaskiewicz/turbo-dom` + `turbo-dom-parser` (npm only, `publish = false`) | 0.8.11 | — | JS DOM runtime + native/WASM parser addon | this repository |

The npm DOM uses JavaScript wrappers over native/WASM parser buffers. Its Jest
and Vitest adapters install the same runtime. The native browser environment is
a separate V8 binding over the Rust tree; see the [backend options](../README.md#dom-backend-selection).
The optional Rust CSS adapter shares computed-style work with the Rust engine,
while the default npm cascade still runs in JavaScript.

## Dependency graph (acyclic)

```
turbo-dom-v8 ──────────────────────────────► turbo-dom-browser-env ◄── turbo-test
                                                 ▲          ▲
turbo-dom ───────────────────────────────────────┘          │
  └──► turbo-dom-layout ──► turbo-dom-raster                 │
                              ▲                            │
                   turbo-dom-tiny-skia                     │
          ▲  │  ▲                 ▲                          │
          │  │  └── turbo-html2pdf-core                      │
          │  └──────────────────────────────────────────────►┘ (canvas measureText)
turbo-dom-v8 ──► turbo-surf-deno-v8 0.4.1 ──► deno family ──► turbo-surf
turbo-dom, -layout, -raster, -browser-env ─────────────────► turbo-surf
```

Repository edges: turbo-dom <- {turbo-html2pdf, turbo-test, turbo-surf}; turbo-dom
depends on no consumer (the V8 generator reads only the upstream crates.io archive and
its committed patches). One `turbo-dom-v8` per graph (`links = "rusty_v8"`); consumers
must use one coherent fork/SDK graph. The current graph uses generated 158
source plus a matching hash-verified native SDK and bindings; the older published
150.x fork is not a substitute. See [PACKAGING-158.md](../crates/turbo-dom-v8/PACKAGING-158.md).

## Publish order

A tag is publication and is not authorized by development integration. The current
product route requires full green CI, exact version checks and verification of
the already published 158 fork and permanent SDKs; it never calls the historical
150 publisher. Follow
[PUBLISHING.md](../PUBLISHING.md), including exact version synchronization and
native SDK evidence, before authorizing a product release.

The intended dependency order is the verified generated V8 fork, `turbo-dom`,
`turbo-dom-layout`, the independently versioned `turbo-dom-tiny-skia` derivative,
`turbo-dom-raster`, `turbo-dom-browser-env`, and npm. Existing registry artifacts
must match their reviewed source; SDK delivery and registry acceptance
remain distinct from local/CI archive proofs. Consumers release only after their
own coherent dependency graphs and rebuilt artifacts pass acceptance.

Historical `cargo package` contents (measured during consolidation release prep,
not re-measured for 0.8.3): turbo-dom 82 files / 256 KiB
compressed; turbo-dom-layout 182 files / 3.9 MiB (the bundled OFL fonts); turbo-dom-raster
18 files / 89 KiB; turbo-dom-browser-env 430 files / 1.2 MiB (all `src/` probes, controls
and cases that `test_support` exposes, the collectors in `scripts/`); turbo-dom-v8 575 KiB.
Those historical measurements and packaging commands do not establish current
158 acceptance. Current source tooling verifies actual derivative/DOM/layout/raster
archives with version-only extracted consumers. V8 native package execution uses
an explicit matching SDK/binding pair; source-only preparation is labeled separately
and does not prove a linked runtime or registry availability.

## How consumers depend on the crates

The following show the dependency shape. A manifest names the registry version
(`turbo-dom = "0.8"`,
`turbo-dom-layout = { version = "0.8", default-features = false }`,
`turbo-dom-browser-env = { version = "0.8", features = ["host-internals"] }`, dev
`features = ["test-support"]`, `v8 = { package = "turbo-dom-v8", version = "~158.0" }`).
A consumer validating the 0.8.11 release candidate before it is published pins the
turbo-dom crates by git `rev` as below.

- **Before publication**: each consumer adds `[patch.crates-io]`
  entries for the required DOM-family crates at one reviewed `rev` on
  `release/0.8.11`. Use the already published `turbo-dom-v8` `~158.0.0` and
  its matching hash-verified permanent SDK/bindings; the old orphan candidate
  branch is not the current V8 dependency route. Re-lock only the intended
  packages after a producer update. No generated source belongs in a consumer
  tree. This repository's temporary root V8 path patch is removed by the
  publisher after verifying the registry crate.
- **After publication**: drop the `[patch.crates-io]` section and re-lock only the
  turbo-dom crates (`cargo update -p turbo-dom -p turbo-dom-layout -p turbo-dom-raster
  -p turbo-dom-browser-env -p turbo-dom-v8`, whichever apply). Guards: one turbo-dom
  and one turbo-dom-v8 in `cargo tree`; no `v8`/`v8x`/`turbo-surf-v8`.

## CI

Current 0.8.11 preparation remains local. The workflow description below is not
authorization to open a PR or start remote CI. Final exact-source platform and
consumer checks remain pending.

Full manual pre-release CI can include macOS with `darwin=true`; this runs no
publisher. Require green PR checks on each reviewed head, plus the full macOS
release matrix. Default PR CI omits macOS. A ready PR push starts fresh checks;
previous green results retain their original source identity. Mutation sweeps
run separately. See [PUBLISHING.md](../PUBLISHING.md).

`.github/workflows/ci.yml` (toolchain 1.98.0). Pull requests, manual dispatches and release workflow calls run it on
Linux runners plus Windows x64 (the napi build and the v8 matrix); the macOS arm64 builds
and jobs are added by a manual dispatch with `darwin=true` or a release workflow
call with `darwin: true`.
Every job that builds a shipped Linux binary (the napi matrix and publish.yml's `crates`)
runs on `ubuntu-22.04` / `ubuntu-22.04-arm` (glibc 2.35). publish.yml's `npm` job builds no
addon: it ships the napi matrix's `.node` artifacts and builds only the WASM targets. The
napi matrix and the npm job run `scripts/check-glibc-ceiling.sh` (`readelf -W --dyn-syms -V`, which reads any ELF machine) on the
linux-gnu addons, named explicitly. It fails above GLIBC_2.35, on a missing file, on a
readelf failure and on a binary with no GLIBC_ symbols (self-test
`scripts/test_check_glibc_ceiling.py`, run by `guards`). Test-only jobs stay on
`ubuntu-latest`. A newer push to a pull request cancels the PR's superseded run: the
`concurrency` group is per PR, with `cancel-in-progress` for `pull_request` only. Manual dispatches and the `workflow_call` from `publish.yml` each get a group of their own
(`github.run_id`), so they are never cancelled or dropped as pending. The browser-env tarpaulin
`--timeout` bounds the whole test binary, so it is sized for the full lib suite (turbo-dom#235).

| job | what |
|---|---|
| base | napi addon matrix (linux x64 glibc/musl, linux arm64, windows x64; + macOS arm64 when `darwin=true`), WASM build, `cargo test -p turbo-dom-parser --lib`, `cargo test -p turbo-dom` + churn allocation gate, clippy `-p turbo-dom -p turbo-dom-parser` (+ wasm front-ends), JS / vitest / jest / html5lib conformance |
| layout (linux; + macOS in release) | clippy (default / `svg,perf,serde,test-support` / no-default); tests default, `--no-default-features` (exact red list via `scripts/check-baseline-red.py`), `svg`, `perf`, `serde,test-support`; wasm32 check (no default features); musl check |
| raster (linux; + macOS in release) | clippy + tests, default, `--features avif` and `--features jxl`; `coretext` / `gpu-metal` clippy and checks on macOS (release run), `gpu-metal` check on Linux |
| v8 + browser-env | linux x64/arm64, windows x64 (+ macOS arm64 in release) × default/simdutf: generate the pinned 158 fork and restore its hash-verified patched SDK and bindings from permanent release assets, verify archive/binding hashes, fork tests (no ignored interceptor tests), browser-env tests default and `host-internals,test-support`, and the latter twice more: with `TURBO_DOM_ATTACH_PATH=1` (the split bootstrap + attach install) and with `TURBO_DOM_SNAPSHOT_PATH=1` (test isolates from the startup snapshot, every install rehydrate + attach with 0 engine scripts; turbo-dom#249), separate target dirs per crate × variant |
| msrv | `cargo +1.89 check --all-targets` for turbo-dom, -layout, -raster |
| guards | `check-versions.py`, `check-no-selector-dual.sh`, 158 generator/package self-tests + `generate_158.py --check`, historical 150 reproduction, generated raster dependency checks, `scripts/` and `tools/parity` self-tests, `verify-copied.sh` (verbatim + current), `verify-copied-collectors.sh`, `verify-copied-layout.sh` |
| coverage | tarpaulin 0.37.5 (LLVM, ubuntu) per crate with `--fail-under` floors (blocking) |
| complexity (rust, js) | cyclomatic complexity <= 9: `cc-check` (turbo-html2pdf, pinned rev) over tracked `.rs` files except browser-env, oxlint over `src/` (npm runtime); both blocking. Browser-env remains excluded from both scans (#490). |

### Coverage

The table below is historical consolidation measurement history, not current
0.8.11 coverage. A confirmed LLVM mapper false pass means earlier layout/raster
rates cannot be used as final release evidence. Final runs must use the reviewed
[source-pinned corrected tool](../scripts/install-tarpaulin-ci.py), preserve all
configured floors and record source, tool, feature and timeout identity. Earlier
core/parser 100% reports also remain tied to their own source/tool. The earlier
AVIF coverage timeout produced no measurement. See the [current closeout status](RELEASE-v0.8.11.md#coverage-closeout-status).

AVIF coverage now has a 4800-second (80-minute) whole-binary budget in both CI matrices and the local helper. Native validation took about 50-54 minutes; this gives about 50% headroom over the slower run while keeping the full corrupt corpus and the 99.9% raster floor. Normal CI uses unfiltered `cargo test -p turbo-dom-raster --features avif` with no explicit command timeout; it does not inherit Tarpaulin’s limit. The earlier 2400-second timeout remains a failed attempt, not a coverage result.

Browser-env coverage has a 3600-second whole-binary budget. In
[run 50231405235](https://github.com/miaskiewicz/turbo-dom/actions/runs/50231405235),
the library started at 05:27:09.860 UTC and was stopped at 06:07:09.964 UTC,
exactly 2400.10 seconds later. It had completed 1712 of 2067 outcomes
(1704 passing, eight ignored), with its last successful test 32.57 seconds before
the cutoff. Three earlier perf controls each took about 162 seconds, and a sampler
refresh control took 119 seconds. This records steady progress, not an observed
hang. The partial run produced no coverage measurement. The one-hour cap gives
50% headroom over the cutoff and about 700 seconds over a simple count-based
projection; that projection is not a completion guarantee. All cases, features,
the 97.5% floor and failure-artifact upload remain in place. A future timeout
still fails and needs its own progress review.

The gates are the line coverage reached by the coverage phase (tarpaulin 0.37.5, LLVM
engine, `--include-files 'crates/<crate>/src/*'`; measured on macOS arm64, gated in CI on
ubuntu), rounded down. They block the workflow (and so `publish.yml`):

| crate | measured | gate |
|---|---|---|
| turbo-dom | 100% (P5-cov-core; 88.33% (6327/7163) at 0.6.0); step 4: 98.98% (11859/11981) after the bug-fix round → 100% (11907/11907) | 100 |
| turbo-dom-layout | 90.63% (8450/9324); P5-cov C2: 93.22% (10113/10849) → 96.93% (10631/10968); C2c (cssom_view scroll/text/range/visibility): 99.86% (10934/10949); 0.7.0: 99.85% after the layout work (a394b15, 7dd4053) | 99.75 |
| turbo-dom-raster | 77.23% (1184/1533); P5-cov: 100% (1533/1533) | 99.9 |
| turbo-dom-raster `--features avif` | P5-cov: 79.63% (1337/1679) → 100% (1666/1666) | 99.9 |
| turbo-dom-raster `--features jxl` | P5-cov: 79.31% (1246/1571) → 100% (1559/1559) | 99.9 |
| turbo-dom-browser-env (`host-internals,test-support`) | 88.59% (14538/16411); P5-cov (C3): 89.35% (15577/17434) → 93.21% (16086/17257), default features 93.14%; C3c: → 94.35% (16258/17231); C3c round 2: → 95.71% (16486/17225); merged C3/C3b/C3c/C3d: → 96.99% (16740/17259); C3 round 4: → 97.19% (16779/17264), default features 97.12%; C3 round 5: → 97.32% (16851/17315), default features 97.25%; C3 round 5 + C3e: → 97.68% (17102/17509) | 97.6 |
| turbo-dom-parser, `src/core.rs` only (`--include-files src/core.rs`) | no gate before step 4: 38.80% (142/366) → 100% (349/349) | 100 |

The coverage phase (P5-cov) added behaviour-asserting tests and set each gate at the value
it reached: the target was >= 99.5 per crate, with turbo-dom-browser-env accepted at 97.6 for
0.6.0 (its remaining lines are on the post-release list with the complexity refactor).
turbo-dom-v8's fork delta is covered by its own tests (the v8 job). The raster
default, AVIF and JXL floors are 99.9% by explicit release policy; this does not
turn earlier below-floor measurements into passes. Historically, turbo-dom-raster
reached 100% in
every configuration CI tests (P5-cov-raster: 79.02% → 100% default, measured at the
consolidation tip be87ef2); its new pixel expectations come from Chrome 156 controls
(`scripts/canvas-ops-chrome-control.mjs`, `scripts/raster-avif-chrome-control.mjs`, new cases in
`scripts/paint-chrome-control.mjs`), and the unreachable defensive branches it had were removed
as provably dead (crate README, "Gates"). (turbo-dom#22's 47.5% was
measured without the `--include-files` filter, i.e. counting other packages' files.)

turbo-dom reached 100% in P5-cov-core: the html5lib fixtures run through the UTF-16
tokenizer fork too; `scripts/rtdom-core-chrome-control.mjs` (fixture
`rtdom_core_chrome156.json`) pins tokenizer states, fragment contexts, selector syntax and
DOM API edge cases against Chrome 156 (asserted by `tests/rtdom_core_chrome.rs` and, for the
npm engine, `test/selectors-core-chrome.test.mjs` / `test/fragments-core-chrome.test.mjs`);
code the crate provably never runs (upstream tokenizer options it never sets, html5ever
paths that never fire, impossible node variants) was removed or became `unreachable!()`
with its proof in place. Gaps this surfaced were filed and fixed against the control:
turbo-dom#91, #92, #96, #98.

The bug-fix round's CSSOM work (turbo-dom#90 / #97: `rtdom::css_shorthand`) left it at 98.98%;
step 4 brought it back to 100% with new rows in the CSSOM controls
(`scripts/make-css-{shorthand,longhand}-cases.py`, recaptured in Chrome 156), direct tests of
the table queries and of embedder-admitted values (`tests/css_shorthand_api.rs`), and the
module's provably dead branches removed or `unreachable!()`. turbo-dom#115 (a `var()` nested
in `calc()` was rejected) was fixed against the control; the rows still spelled differently —
math functions, `hsl()` hues, relative colors and a few shorthand spellings, shared with the
npm port — were `KNOWN_GAPS` under turbo-dom#117, fixed before the 0.6.0 release (the list is
empty).

turbo-dom-parser (the root package) is gated on its parser core, `src/core.rs`, since step 4:
`src/core/conformance_tests.rs` runs every html5lib-tests tree-construction case and every
`rtdom_core_chrome156.json` document / fragment row through both outputs the front-ends ship
(the `Node` tree of `parse` / `parseFragment` and the `Soa` buffer of `parseBuffer`, with
`compatMode` and the node count), plus a Chrome 156-recorded nested-`<optgroup>` case for
`<selectedcontent>`. The processing-instruction marshaling arms became `unreachable!()`
(html5ever never calls `create_pi`), the fragment unwrap no longer has a branch for a
Document child other than the synthetic `<html>` (the fragment case never inserts into the
Document), and the unused `discard_node` was removed. cargo-mutants on `src/core.rs`: 80
caught, 22 unviable, 1 timeout, 2 missed — both equivalent (`ChromeTokens::end` delegation
is unobservable with `RcDom`, whose `pop` is a no-op; `previous < 0` vs `<= 0` in the `Soa`
sibling links, as index 0 is the root and never a child). Its `src/lib.rs` napi / wasm
front-ends and `src/spike.rs` are FFI glue that only runs in Node / a wasm host, so the JS
suite covers them, not tarpaulin.

The npm runtime (`src/runtime/**`, `npm run test:cov`, Node's built-in coverage) went from
99.61% lines / 97.09% branches / 98.83% functions to 100% / 97.39% / 100% in step 4
(`test/bare-v8.test.mjs`: the bare-V8 fallbacks in child processes without `node:module` and
the web globals, against the platform's own answers; `test/runtime-edges.test.mjs`: jsdom /
Chrome 156 differentials; the shorthand table vs the Chrome control), and its gate (`package.json`
`test:cov`) rose from 99 / 95 / 95 to 100 / 97.3 / 100.

### Complexity

Since 0.8.3, both blocking gates enforce cyclomatic complexity <= 9: Rust over
tracked `.rs` files outside `crates/turbo-dom-browser-env/`, and JS over the npm
runtime in `src/`. Browser-env remains excluded from both scans after its
build-breaking extractions were reverted (#490); the whole-repository #379 goal
remains incomplete. There is no per-function allow-list or baseline. turbo-html2pdf's
own crates retain cc < 6. See CLAUDE.md "Complexity gates" for tools and commands.

The original gate used <= 15, chosen from the distribution measured when it landed:

| scope | functions | > 5 | > 10 | > 15 | > 20 | > 25 | > 30 | > 40 | max |
|---|---|---|---|---|---|---|---|---|---|
| Rust, all tracked `.rs` | 10137 | 380 | 113 | 48 | 21 | 11 | 8 | 4 | 145 |
| JS, `src/` | 1136 | 141 | 50 | 24 | 10 | 7 | 4 | 2 | 50 |

At 15 that backlog was 72 functions (0.6% of the code's functions); 10 would triple it (163)
and reach into ordinary dispatch code, while 20 would leave a 16-20 band whose branch sets
are already too large to test exhaustively. The JS scope was then widened to the
browser-env crate's shipped JS (`crates/turbo-dom-browser-env/src`, which runs in V8 on every
page); measured 2026-10-28 the backlog is 59 Rust functions and 228 JS functions (45 in
`src/`, 183 in browser-env).

For 0.6.0 and 0.7.0 both jobs were **report-only** (`continue-on-error`; the workflow and
`publish.yml` stayed green): a failing job wrote the functions over the limit to its step
summary, the authoritative backlog. The 0.8.0 refactor (turbo-dom#297, behaviour-preserving,
coverage as the safety net) drove both counts to zero, and since 0.8.0 both jobs are
**blocking**. The 0.8.3 ceiling and scan boundaries above supersede the original
cc <= 15 gate.

`crates/turbo-dom-layout`'s old cc <= 5 allow-list for the surf-origin `cssom_view` modules
is superseded by this gate.

## Startup snapshot install (turbo-dom#249)

turbo-dom-browser-env 0.7.0 adds an opt-in install from a V8 startup snapshot:
`snapshot_blob()` (built once per process from its own V8, never shipped) and
`install_from_snapshot(html)`, which owns the isolate it creates. A snapshot install runs
0 engine scripts; CI asserts that for every install of the suite's third run
(`TURBO_DOM_SNAPSHOT_PATH=1`). Install cost, darwin-arm64, release, min / median of 30
(`examples/snapshot_install_cost.rs`):

| | min | median |
|---|---|---|
| fresh isolate + `install_with_html` | 21.04 ms | 22.63 ms |
| `install_from_snapshot` (isolate included) | 4.99 ms | 5.38 ms |
| `snapshot_blob()` build, once per process | 171 ms | |

## Parity harness

`tools/parity/` renders pinned corpora through built napi addons (turbo-html2pdf PDFs and
`layoutBoxes`, turbo-surf static screenshots and live-render dumps) and compares sha256
manifests against retained release checkpoints (v0.6.0 onward):

```sh
tools/parity/fetch-inputs.sh                                  # pinned upstream inputs (git archive)
python3 tools/parity/parity.py run OUT --html2pdf h2p.node --html2pdf-svg h2p-svg.node --surf surf.node
python3 tools/parity/parity.py compare OUT b-0.7.0 --expect tools/parity/expected/<change>.json
python3 tools/parity/parity.py record OUT <checkpoint>        # after a reviewed set of intended changes
python3 -m unittest discover -s tools/parity -p 'test_*.py'   # self-test, no addons (CI)
```

Every intended output change is an expected-diff file (`tools/parity/expected/`); a
listed output that did not change fails as stale. See [tools/parity/README.md](../tools/parity/README.md).

## Review guide

Each step is one merged branch; inside it, commits follow the same structure so a
reviewer can skip the mechanical ones: **verbatim copy** (message records the source repo
+ SHA; checked by a committed `scripts/verify-copied*.sh`) -> **scripted rewrites**
(allow-listed in that script) -> **mechanical fmt/lint** -> **small semantic commits**
-> **docs**. The per-test move manifest is [CONSOLIDATION-TESTS.md](CONSOLIDATION-TESTS.md).

| step (merge) | commits | review focus |
|---|---|---|
| S0 V8 (`d305f5e`) | 6ceaa16 workspace exclude + parser `publish = false`; 1f66290 V8 regression tests ported from turbo-test; 7f31adc generator + delta patches + pins; 7f33b46 release + candidate scripts; 5450319 docs; 0cec64e generate from the upstream crates.io archive | `crates/turbo-dom-v8/patches/*`, `pins.json`; nothing generated is committed |
| S0 binding (`813db5d`, `c7f92a4`) | 308f73a verbatim move (turbo-test@cb5c64e, `verify-copied.sh verbatim`); 6ced937 scripted crate wiring; fb8b36a lint allow; eb7c216 rustfmt; 4a5df1f `rtdom::css_values`; f2df98a public API (crate surface, host-internals, test-support); f88ce54 `native-sdk-frame-read`; c3cd707 docs; c7f92a4 link turbo-dom-v8, fork accessor | `verify-copied.sh current` lists the 7 semantic edits; `crate_surface.rs`, `host_internals.rs`, `test_support.rs` |
| S1 relocation (`2c3bcef`) | 7f9f02c / c762a72 / c95a888 verbatim copies (turbo-html2pdf@e2d7c4d, turbo-surf@b1de4eb); fedd864 `verify-copied-layout.sh`; 85aadc2 / 6b0b7d6 / 4ec26b4 scripted renames; 68e9bcf fmt; 8ec8eb2 manifests + small manual fixes; f82a5a1 docs; 58c1e04 tarpaulin config | `scripts/verify-copied-layout.{map,rules}`; zero output diffs |
| S3a selectors (`d83ef0d`) | 0fda519 Chrome fixes; 7c52d4b Chrome 156 control; 70fa2d5 / aa07681 frozen engine + dual gate (later deleted); f83dc2d / 4d5a63d docs; 3751f34 edge tests | `crates/turbo-dom/tests/fixtures/cascade_selectors_chrome156.json`, [selector-engine.md](selector-engine.md) |
| parity harness (`7dfc1d9`) | corpora, pinned inputs, checkpoints, expected diffs | `tools/parity/` |
| S2 DOM swap (`4463654`) | 33df5f6 `Tree::parse_with`; ff02985 TreeView + markers + runtime options; f3b0e1d equivalence gate + adapted tests; 562bad9 legacy twins; af25a7e `Navigator`; 49b29ab / abdcb3c docs; 2676799 tarpaulin config | `tests/tree_input_equivalence.rs` |
| S3b unify (`ba96d9e`, `6b58d7b`) | 645a520 re-freeze; 0d20a26 Navigator-generic matching + cascade API; ce77776 layout on the engine; 35da6bd … a53ccaa gate tooling; 62d721f expected-diff files; 5006123 docs; e1d0304 delete old engine + dual gate (adds `check-no-selector-dual.sh`); f8e05b4 edge tests | Current selector/cascade Chrome fixtures and tests; pre-release build parity deltas retired |
| S4 surf mode (`9cac873`) | 9dceb39 verbatim CSSOM-View modules (turbo-surf); c31844e expected diff for the `t:` exception; baaa40c `live` + `cssom_view`; 6af9f78 cc split; cb2387f `parse_for_supports`; b057664 / 5f5e927 / 152415f docs | budgets/errors in `live`; current CSSOM-View tests |
| S5b release readiness | e7f24ed 18 `test_support` consts; ee611bd verbatim collectors + `live-css-host.md` (turbo-test@39b5911); cec985a repoint to `src/`; 2491647 `verify-copied-collectors.sh`; 712fca5 versions 0.6.0; 1f4b1f8 baseline-red checker; 0fcfa27 parity self-test; 9de23cc guard tolerates its own name; 1616229 `check-versions.py`; 6c69541 CI; 4470d06 publish workflow; 6cf7866 crate LICENSEs; docs | no behaviour change: cargo results identical to 9cac873 plus the new tests |
