# Synchronous npm node fixtures with helpers

The npm authored-document worker and Chrome for Testing 158.0.8127.88 ran `dom/nodes/Element-remove.html` and `dom/nodes/Node-constants.html` at WPT revision `e4262470e942d456c363f674c6b5eec749845aca`. Both hosts completed with the same 12 named subtests. Chrome passed all 12; npm passed nine and failed three. The failures remain failures in the battery: one reports a missing inherited `hasOwnProperty` on the live child NodeList, and two report missing constants on the Node interface object. No exception assertion, frame, parser-time script dependency, or asynchronous task is involved.

The fixture and helper bytes are pinned in `harness/dom-wpt/cohorts/nodes-npm-authored.mjs`; the worker also checks both testharness files. `smoke.json` SHA-256: `d2f8b1623f4de896aefe33981e09b0be82edb553c10e0ef8d90eb40ca0d61b0f`. It contains exact source hashes, both raw outputs, the Chrome executable hash, and the Node version. The local parser addon was `4f7de29ee31a0a31cef3a9f0c60b7ac18d31347ea4cf32d60810dd5231da3a8a`; this hash identifies the binary used, not its build source.

Run `nodes-npm-authored-worker.mjs WPT_ROOT SOURCE` and `chrome-worker.mjs WPT_ROOT SOURCE CHROME PLAYWRIGHT`, then compare harness completion and ordered subtest names and statuses. This targeted smoke does not claim a full battery run.
