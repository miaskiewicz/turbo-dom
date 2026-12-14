# Synchronous npm document fixtures

Three exact authored HTML fixtures were run with the npm worker and Chrome for Testing 158.0.8127.88. Both hosts completed with the same ordered 21 subtest names. Chrome passed all 21; npm passed 16 and failed five. Those failures stay visible: one concerns `createHTMLDocument().contentType`, one a missing `DOMImplementation` global, and three `getElementById` empty, null, and undefined input handling. These fixtures do not need parser-time execution, frames, asynchronous tasks, or cross-realm exception assertions.

The WPT checkout was at `e4262470e942d456c363f674c6b5eec749845aca`. `smoke.json` SHA-256: `8c5e79977348d88e15215030b08b0e96befcde70cddd3658bf14ce6b920664d0`; it contains exact source hashes, both raw outputs, the Chrome executable hash, and the Node version. Fixture hashes are pinned in `harness/dom-wpt/cohorts/nodes-npm-authored.mjs`. The local parser addon was `4f7de29ee31a0a31cef3a9f0c60b7ac18d31347ea4cf32d60810dd5231da3a8a`; this hash identifies the binary used, not its build source.

Run `nodes-npm-authored-worker.mjs WPT_ROOT SOURCE` and `chrome-worker.mjs WPT_ROOT SOURCE CHROME PLAYWRIGHT`, then compare harness completion and ordered subtest names and statuses. This targeted smoke does not claim a full battery run.
