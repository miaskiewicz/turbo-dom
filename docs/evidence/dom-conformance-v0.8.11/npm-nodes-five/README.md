# Additional npm attribute and clone fixtures

Five exact authored HTML fixtures were run with the npm worker and Chrome for Testing 158.0.8127.88. Both hosts completed with the same ordered 24 subtest names. Chrome passed all 24; npm passed four and failed 20. Those failures stay visible: six report missing attribute `nodeValue`, 12 report a missing `CharacterData` global, and two report SVG namespace or qualified-name clone differences. These fixtures do not need parser-time execution, frames, asynchronous tasks, or cross-realm exception assertions.

The WPT checkout was at `e4262470e942d456c363f674c6b5eec749845aca`. `smoke.json` SHA-256: `60cd643704f267b8beaa65f2bd594851d2ae7a4f5912d902b4a5f7550940f8d0`; it contains exact source hashes, both raw outputs, the Chrome executable hash, and the Node version. Fixture and helper hashes are pinned in `harness/dom-wpt/cohorts/nodes-npm-authored.mjs`. The local parser addon was `4f7de29ee31a0a31cef3a9f0c60b7ac18d31347ea4cf32d60810dd5231da3a8a`; this hash identifies the binary used, not its build source.

Run `nodes-npm-authored-worker.mjs WPT_ROOT SOURCE` and `chrome-worker.mjs WPT_ROOT SOURCE CHROME PLAYWRIGHT`, then compare harness completion and ordered subtest names and statuses. This targeted smoke does not claim a full battery run.
