# Synchronous npm form and moveBefore fixtures

Four exact authored HTML fixtures were run with the npm worker and Chrome for Testing 158.0.8127.88. Both hosts completed with the same ordered 13 subtest names. Chrome passed all 13; npm failed all 13. The failures remain visible: early assertions identify namespaced ID/form association, missing `moveBefore` methods, and NodeIterator traversal. Because assertions stop at the first failure in a subtest, the later assertions in those subtests are not independently validated. These fixtures do not need parser-time execution, frames, asynchronous tasks, named window globals, or cross-realm exception assertions.

The WPT checkout was at `e4262470e942d456c363f674c6b5eec749845aca`. `smoke.json` SHA-256: `213e0580c98b87df403ed715a59c131fdb11efa47b9e7ff55c4c8204c0d52fc0`; it contains exact source hashes, both raw outputs, the Chrome executable hash, and the Node version. Fixture hashes are pinned in `harness/dom-wpt/cohorts/nodes-npm-authored.mjs`. The local parser addon was `4f7de29ee31a0a31cef3a9f0c60b7ac18d31347ea4cf32d60810dd5231da3a8a`; this hash identifies the binary used, not its build source.

Run `nodes-npm-authored-worker.mjs WPT_ROOT SOURCE` and `chrome-worker.mjs WPT_ROOT SOURCE CHROME PLAYWRIGHT`, then compare harness completion and ordered subtest names and statuses. This targeted smoke does not claim a full battery run.
