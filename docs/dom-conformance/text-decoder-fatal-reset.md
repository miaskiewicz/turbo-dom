# Fatal TextDecoder stream errors

The native window/worker and npm window profiles select `text-decoder-fatal-reset`.
This decision applies only to the decoder supplied by turbo-dom.

The [Encoding Standard decode algorithm](https://encoding.spec.whatwg.org/#dom-textdecoder-decode)
clears the streaming flag after a fatal decoding error. The next call starts a
new decoder and checks for a byte order mark again. Spec mode follows that
rule across all fatal encodings.

Chrome 158 keeps stream state if the failing call used `stream: true`. For
UTF-8, UTF-16LE, UTF-16BE and ISO-2022-JP, Chrome consumes the rejected chunk. It can retain
an odd final byte or a trailing high surrogate. It also remembers a byte
order mark seen before the error. The compatibility profile follows this
behavior. A final call without streaming ends the stream in both modes.

The [Chrome 158 control](../../harness/dom-wpt/oracles/text-decoder-fatal-reset-chrome-158.json)
records 31 sequences, including a Shift_JIS comparison. The
[collector](../../scripts/text-decoder-fatal-chrome.cjs) takes the pinned Chrome
executable as its first argument. It uses Playwright Core from `PLAYWRIGHT_CORE`
or the local package. The Rust tests replay the same
[probe](../../crates/turbo-dom-browser-env/src/text_decoder_fatal_probe.js) in
native window and dedicated worker contexts.

As of the v0.8.12 batch, npm owns each Window's decoder class and selects the
same profile. Fatal decoders and ISO-2022-JP use the shared `encoding_rs` engine
through the selected native or WASM parser. Other nonfatal codecs use the
captured host decoder after BufferSource conversion. Host constructors and
prototypes remain unchanged. Borrowed calls work across genuine npm Window
decoders; forged prototypes fail their private brand check.

The [74-case control](../../harness/dom-wpt/oracles/text-decoder-recovery-0812-chrome158.json)
adds every partition of the redundant ISO-2022-JP escape, whole-chunk errors,
legacy unread-byte recovery and an unrelated live stream. Its strict reference
explicitly recreates a Chrome decoder after each error; that is a reset model,
not a claim that Chrome itself follows the strict policy. Native window/worker
and npm native/WASM tests replay those cases in both profiles.

The [Encoding WPT adapter](../../harness/dom-wpt/suites/text-codecs/README.md)
runs 57 subtests from four pinned sources. Strict mode requires all 57 passes.
Chrome mode retains three BOM-reset failures and a separate shared-input failure
as exact expected failures;
a different failure message or an unexpected pass fails the adapter. These
Encoding cases do not increase the DOM-only WPT denominator.

An injected parser needs the optional `TextDecoderState` capability for fatal
and ISO-2022-JP decoding. Older bindings report its absence explicitly. The
Window still needs the host TextDecoder for label/dictionary conversion and
other nonfatal codecs, as before. This is not a bare-host codec polyfill.

Shared backing is selected independently through
[`text-decoder-shared-input`](text-decoder-shared-input.md). Both profiles keep
input conversion before option getter effects, reject resizable/growable backing
and decode detached fixed buffers as empty. This does not reclassify those rules
as fatal-error reset behavior.
