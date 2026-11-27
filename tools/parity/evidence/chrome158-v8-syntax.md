# Chrome 158 JavaScript and Wasm control

Recorded on 2026-11-27 with official mac-arm64 Chrome for Testing Stable 158.0.8127.88. The source/version/binary chain and runtime receipt are in [chrome158-rtdom-core.md](chrome158-rtdom-core.md). DevTools reports V8 15.8.62.31.

- Probe `scripts/v8-syntax-chrome-control.mjs`: SHA256 `bceb3fcfb013a1270217b177b2ed0277484a15f32154a8fa3935928bf3e1ae63` (Biome 2.6.9 formatted before final recapture).
- Playwright Core: 1.58.2; probe launch flags: `--use-mock-keychain`, `--password-store=basic`, headless.
- Control `crates/turbo-dom-browser-env/tests/fixtures/v8_syntax_chrome158.json`: SHA256 `947a62b5eec87252a068574c4dc8040599f51a049f61de778ace32ba992f00a6`.
- Coverage: eight script parses/early errors, four module parses/early errors, three Wasm validations. The control records input bytes/source and exact result/error fields.

This records independent browser behavior only. Compare against the actual rebuilt V8 15.8 engine before asserting parity; an HTML parser run cannot establish JavaScript/Wasm parity.
