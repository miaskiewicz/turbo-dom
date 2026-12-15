# DOMTokenList forEach Chrome control

`chrome-control.cjs` runs direct controls against Chrome for Testing
158.0.8127.88. It checks per-realm `Array.prototype.forEach` identity, property
descriptor, generic borrowed calls, callback errors and mutation during
iteration. The source and output SHA-256 values are
`f3bb0a456ce3a8482a2fa1f4637c826a470b1b5d7e9df28cbd473a9f1e717fde` and
`38be2e55860017e5625363c80784c3d81bba1c7eec65607b4c36e5bb36f82153`.
The Chrome executable SHA-256 is
`61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`.

The WPT `dom/lists/DOMTokenList-iteration.html` previously had one
browser-env failure: `classList inheritance from Array.prototype`. Its host is
provisional because it uses a source guard and suppresses harness output.

After the change, the guarded native worker produced six passing subtests,
matching all six names and statuses in the saved Chrome 158 battery. The
worker output is `native-wpt-result.json` (SHA-256
`33cf83d57c5781676f11c6fb3c33b4d7e75ebbdfadb86fd3eb2b60aee54f56c6`).
The probe was built with `cargo build --offline -p turbo-dom-browser-env
--example wpt_document_probe` on source `9f984bca4` with the token-list change
and its tests uncommitted. The probe SHA-256 is
`f33cbd024b011be302259c64520e851a6f8b19528b0ee30c0d9af48952367915`.
The focused Rust contract and startup-snapshot identity tests also passed.

After rebase, the same six results were reproduced with a probe built from clean
commit `a5451e1d8` using the command above. The probe SHA-256 is
`8ef8aa2e33ed0844b920bcf1ec727d0d9a59598ed32ada0a839ac46cfe6bbe13`;
the result JSON SHA-256 is unchanged. The focused contract and two-context
snapshot tests passed at that commit.
