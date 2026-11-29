# Chrome 158 UTF-16 DOMParser control

Captured 2026-11-27 in the pinned official mac-arm64 Chrome for Testing Stable 158.0.8127.88, with the binary and V8 identity documented in [chrome158-rtdom-core.md](chrome158-rtdom-core.md). The existing UTF-16 probe was evaluated unchanged in Chrome's DOMParser and fragment parser; no producer host function was supplied.

- Runner `scripts/utf16-parser-chrome-control.mjs` SHA256 `81ae02c3767ab9cc5c1786ad209f3091c26e2725ec2ccdc8cdd5251fe83ed8f8` (Biome 2.6.9 formatted before final recapture).
- Original probe `crates/turbo-dom-browser-env/src/utf16_parser_probe.js` SHA256 `24f247cbe9c65b33a528e5b60aaae2da8a0014b2eb4ec782cd7edcf22c63318f`.
- Chrome 158 recording `crates/turbo-dom-browser-env/src/utf16_parser_chrome158.json` SHA256 `0e78e030690497722a26081d871950df7fe9550f3a498cd64eb994dadfcd4aed`.
- Historical Chrome 155 recording SHA256 `8c5bada33e40db560fd97db97a8d91a6c21486cb8f4633265131b477555121c1` remains untouched.

The Chrome 158 `result` is structurally identical to the historical Chrome 155 `result` in all six fields: parsed tree, fragment tree, serialization, textarea, script and doctype. The transport includes lone surrogates and non-BMP characters as UTF-16 code units. No expectation update is justified by this control.
