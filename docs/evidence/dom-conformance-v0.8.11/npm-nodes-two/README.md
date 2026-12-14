# Synchronous npm shadow and attribute fixtures

Two exact authored HTML fixtures were run with the npm worker and Chrome for Testing 158.0.8127.88. Both hosts completed with the same ordered three subtest names. Chrome passed all three; npm passed two and failed one. The failure remains visible: the attribute helper reports missing `nodeValue` before checking `removeAttributeNS`. These fixtures do not need parser-time execution, frames, asynchronous tasks, or cross-realm exception assertions.

The WPT checkout was at `e4262470e942d456c363f674c6b5eec749845aca`. `smoke.json` SHA-256: `8901b49ff423e513f172249ce113ad8d919bca9aaf4dfdb69b3c4f04bceac014`; it contains exact source hashes, both raw outputs, the Chrome executable hash, and the Node version. Fixture and helper hashes are pinned in `harness/dom-wpt/cohorts/nodes-npm-authored.mjs`. The local parser addon was `4f7de29ee31a0a31cef3a9f0c60b7ac18d31347ea4cf32d60810dd5231da3a8a`; this hash identifies the binary used, not its build source.

Run `nodes-npm-authored-worker.mjs WPT_ROOT SOURCE` and `chrome-worker.mjs WPT_ROOT SOURCE CHROME PLAYWRIGHT`, then compare harness completion and ordered subtest names and statuses. This targeted smoke does not claim a full battery run.
