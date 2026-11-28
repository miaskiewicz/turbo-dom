# Chrome Stable update and parity runbook

Use this process for every Chrome baseline change. Keep each historical control under its original versioned name. A new browser result is evidence, not permission to accept a producer failure.

## 1. Select and pin the browser

1. Read the latest **Stable Channel Update for Desktop** announcement for the target platform and the Chrome for Testing Stable channel metadata. Note the UTC check time, platform, rollout distinction, exact four-part version, download URL and revision. Beta, Dev, Canary and an installed Chromium build are not substitutes.
2. Fetch the immutable Chromium `DEPS` at the chosen Chrome tag. Record its `v8_revision`; read `include/v8-version.h` at that exact V8 commit. Keep the announcement, channel metadata, DEPS and header URLs in the receipt.
3. Download the exact platform binary from the official Chrome for Testing URL. Hash the archive and executable, then review and update `scripts/agent/chrome-oracle-pin.json`. Run `scripts/agent/chrome-oracle-identity.py` with `--pin scripts/agent/chrome-oracle-pin.json` plus the expected version, platform and URL; it fails if the binary, live V8 version or hashes disagree. Archive the receipt with each recording batch.
4. Launch the binary with the probe's existing flags. Capture `Browser.getVersion` or equivalent runtime identity as well as the executable hash; record launch flags, viewport, DPR, locale, timezone, fonts, OS and headless mode. A version string alone does not prove the environment.

For the 2026-11-27 mac-arm64 selection: the [desktop Stable announcement](https://chromereleases.googleblog.com/2026/11/stable-channel-update-for-desktop_01734282054.html) lists 158.0.8127.88/.89 for Mac; [Chrome for Testing Stable](https://googlechromelabs.github.io/chrome-for-testing/) supplies 158.0.8127.88 for mac-arm64. Its [immutable DEPS](https://chromium.googlesource.com/chromium/src/+/refs/tags/158.0.8127.88/DEPS) pins V8 `b601a2347f005e8bfadd32f285df97ffba5cf1bd`, whose [version header](https://chromium.googlesource.com/v8/v8/+/b601a2347f005e8bfadd32f285df97ffba5cf1bd/include/v8-version.h) says 15.8.62.31. The mac-arm64 ZIP SHA256 is `6caf16b007aafaf6d4a4db252262be8ebbf0d91a2af005257e388996dbe463d6`; executable SHA256 is `61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`. Reverify the channel at the next roll.

## 2. Preserve baseline and run old assertions first

Record the source commit, engine runtime version, old control filenames and hashes, probe source hashes, test inventory and gate limits before editing. Run the upgraded engine against unchanged assertions. Save raw output and classify every failure before recording a replacement control. The Chrome 158 fork's source of truth is `crates/turbo-dom-v8/pins-158.json`, its patches and `scripts/prepare_158_native.py` / `scripts/generate_158.py`; historical `pins.json` retains the 150 control. Never relabel an old archive or binding.

## 3. Reuse the parity surfaces

| Surface | Existing entry point and evidence |
| --- | --- |
| Chrome DOM, CSS, layout, paint and parser controls | `scripts/*-chrome-control.mjs`, `crates/turbo-dom-browser-env/scripts/*-chrome-control.mjs`, and `scripts/agent/record-chrome-control.sh`. The wrapper currently defaults to historical Chrome 156; pass an explicitly reviewed binary to probes that support `--chrome` or `CHROME_EXECUTABLE`, and write a new versioned fixture. Format edited probes before capture. |
| HTML and UTF-16 parser | `npm run conformance`, `npm run conformance:rtdom`, `src/core/conformance_tests.rs`, `crates/turbo-dom/tests/parser_positions.rs`, `crates/turbo-dom-browser-env/src/dom_parser.rs` and their source-hashed Chrome controls. Compare tree structure, namespaces, attributes and text across native, WASM, rtdom and DOMParser, not serialization alone. |
| JavaScript and Wasm engine | V8 fork tests, browser-env tests, startup snapshot and native adapter tests. Distinguish V8 syntax and runtime results from Blink/html5ever HTML parsing. |
| Render parity and mutation resistance | `tools/parity/README.md` and `tools/parity/` manifests, inputs, expected deltas and evidence; `scripts/mutation_sweep.py` and `scripts/mutation-sweep-plan.json`. Keep the original negative controls and mutation survivors. Do not widen output tolerances or budgets to make a new engine pass. |
| Navigator and UA surfaces | `scripts/navigator-profile-chrome-control.mjs` and `crates/turbo-dom-browser-env/tests/fixtures/navigator_profile_chrome158.json` capture a routed loopback page's request headers, UA Client Hints and navigator shape under the exact pinned Chrome binary. `crates/turbo-dom-browser-env/src/browser_env.js` holds deliberate consumer defaults; the browser-env key-order controls and `tools/release/npm-css-user-agent-profile-hook-0.8.7.md` cover their separate contracts. Keep consumer overrides distinct from the canonical browser identity. |
| Network/TLS/HTTP2 profile | The downstream network parity and fingerprint harnesses referenced in `tools/parity/manifests/*/tests/turbo-surf-ws.tsv` (`impersonate`, `upload_streams`, `fingerprint`). Re-run them against a local isolated test endpoint and the exact Chrome profile before accepting a wreq or profile update. This producer repository does not own those consumer fixtures or services. |

No Surf application, service or fixture is needed to run the producer's local controls. Coordinate consumer acceptance separately after a coherent single-V8 rebuild; a producer pass is not a downstream pass.

For Chrome 158 mac-arm64, the navigator probe SHA256 is `25fd4686e6e14a2694023c3c61c947c9e6c726432d299c59531f8f67005b1bdb` and its versioned fixture SHA256 is `3231a91c817bbeca63058a5b53c4dfcc3f1b4895d8cd89b8b55452ede3079e09`. The route fulfills `http://127.0.0.1/oracle` in process, so no remote network endpoint is contacted; the loopback secure context exposes UA Client Hints that the initial `about:blank` capture did not. The initial capture is preserved under `.evidence/chrome158/navigator-aboutblank-initial.json` as an environment negative control. Hardware concurrency, device memory and platform version belong to this mac-arm64 host and are not cross-platform expectations.

## 4. Decide each delta

For every failing field, save old control value, old engine value, upgraded engine value and actual pinned Chrome value with matching probe/environment hashes. Change an expectation only when Chrome demonstrates a browser behavior change. If Chrome agrees with the old expectation, fix the implementation and add a regression test. Keep versioned historical controls, negative cases, exact coverage floors, complexity cap, allocations and execution limits.

Use `scripts/agent/compare-chrome-control.py OLD.json NEW.json --ignore /chrome --ignore /playwright_core --out DIFF.json` for complete source-hashed JSON-pointer diffs. Ignore only explicitly listed recording metadata; array-length and missing-field changes remain visible. Review the generated diff before changing a producer assertion.

## 5. Release gates and handoff

Regenerate/check the V8 fork, prove its SDK/bindings/source identity, run its default and feature variants, browser-env adapter and snapshot tests, Rust workspace and all-feature gates, npm native/WASM tests, conformance, parity manifests, coverage, Clippy, format, complexity and version/single-V8 guards. Save exact command, commit, toolchain, target, environment, exit status and artifact hash for each gate. A source build of V8 requires rebuilt SDK archives for every supported platform/variant and Deno compatibility evidence before claiming the migration complete.

At the Chrome 158 mac-arm64 checkpoint, the default fork nextest gate passed 55/55 and its doc gate passed 13 with 14 upstream ignored; the full producer workspace test passed 3,309 tests, zero failures and 13 ignored. The raw workspace log is `.evidence/chrome158/workspace-test-158.log` (SHA256 `498d708bc1cb6b738c79b84b15498ff510fe8d8904c90949e5184026109f9121`). `cargo +stable fmt --all -- --check` passed. The exact 1.99.1 Rust toolchain lacked Clippy/rustfmt components; rustup could not download them in this environment. Available stable 1.99.0 Clippy passed `--workspace --all-targets -D warnings -A clippy::assert_is_empty`; the single allowance covers a lint newly emitted by that toolchain in pre-existing raster assertions. Its log SHA256 is `2bf781f44c37c91c6d69c45ce0089fa2fe1a3a8d2d840fdf80594d11b48357c5`. The Rust complexity gate passed with the locally built `cc-check` from the exact CI pin `923c89f7` (its source matches the current turbo-html2pdf checkout). The pinned oxlint 1.87.0 could not be fetched offline; available oxlint 1.93.0 passed the same JS complexity configuration as a provisional check. These checks do not replace missing platform SDK variants or release CI.

The turbo-surf agent owns wreq and its network profile. Share the exact Stable Chrome receipt and compare consumer evidence only after that agent's own tests and artifact rebuild.

Integrate validated producer commits into local `release/0.8.8` only after its active performance edits are coordinated. Do not push, tag, publish, switch the default npm CSS backend, or claim consumer acceptance from producer gates.
