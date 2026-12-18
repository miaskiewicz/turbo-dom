# Fatal TextDecoder stream errors

The native window and worker profiles select `text-decoder-fatal-reset`.
This decision applies only to the decoder supplied by turbo-dom.

The [Encoding Standard decode algorithm](https://encoding.spec.whatwg.org/#dom-textdecoder-decode)
clears the streaming flag after a fatal decoding error. The next call starts a
new decoder and checks for a byte order mark again. Spec mode follows that
rule across all fatal encodings.

Chrome 158 keeps stream state if the failing call used `stream: true`. For
UTF-16LE and UTF-16BE, Chrome consumes the rejected chunk. It can retain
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

The npm runtime exposes the host's TextDecoder in both modes. On Node
26.11.0 the same probe differed from Chrome in 11 sequences and from the
standard expectations in 10. The native decision does not change host codecs.
