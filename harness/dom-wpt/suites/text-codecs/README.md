# Text codec WPT adapter

Four unmodified sources at WPT revision
`e4262470e942d456c363f674c6b5eec749845aca` provide 57 subtests:

- `encoding/iso-2022-jp-decoder.any.js`: 38.
- `encoding/textdecoder-fatal-streaming.any.js`: 8.
- `encoding/textdecoder-utf16-surrogates.any.js`: 10.
- `encoding/sharedarraybuffer.https.html`: 1, with its pinned isolation headers.

`resources.json` pins source SHA-256 and Git blob IDs, including the original
`testharness.js`. The adapter runs **Window variants only**. The worker META
variants are not counted as passes; separate native worker unit controls cover
streaming recovery. These Encoding tests stay outside the DOM-only inventory.

Run `node harness/dom-wpt/text-codecs-run.mjs --wpt /path/to/pinned/wpt
--engine npm --mode spec --out /fresh/report.json` (one shell line). npm also
accepts `--parser native|wasm`. The native Rust adapter uses
`--engine browserEnv --probe /path/to/parity_probe`; build that example with the
reviewed unchanged Chrome 158 SDK. The native host supports the reviewed
synchronous calls and microtask completion, with a bounded zero-timer harness
queue. It is not a general elapsed-timer or Streams conformance adapter.

Chrome uses `--engine chrome --chrome /pinned/chrome --playwright
/path/to/playwright-core`. Exact executable version and SHA-256 are checked.
Chrome is only the control, so `--engine chrome --mode spec` is rejected.

npm installs the real runtime on a fresh Node global for each source. The
original realm TypeError remains intact; no assertion constructor is rebound.
Harness-owned timers are cleared only after explicit completion. Rust runs the
same unmodified harness in a native Window. Both adapters attest their profile.

Strict mode requires 57 PASS. Chrome mode requires 53 PASS and the exact four
XFAIL messages observed in pinned Chrome: three BOM resets and shared input. Raw WPT statuses/messages
remain in every report. Wrong inventory, timeout, changed error, XPASS or any
unexpected failure returns a failing exit code. `expectations.json` records the
reviewed independent Chrome report hash; it never changes strict expectations.

Final source-specific results live in
`harness/dom-wpt/evidence/v0.8.12-batch2/final-inputs/`. Earlier reports in the
parent and `final/` folders cover the initial three-source / 56-case suite.

For the shared-buffer variant, Chrome navigates to an intercepted loopback HTTP
fixture with the exact upstream COOP/COEP headers. Loopback is a trustworthy
context; the adapter requires `crossOriginIsolated` before testing. npm and the
native V8 host already supply genuine shared buffers. This checks decoder input
conversion, not browser isolation policy or SharedArrayBuffer exposure policy.
