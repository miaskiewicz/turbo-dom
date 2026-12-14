# Additional synchronous npm node fixtures

Seven exact authored HTML fixtures were run with the npm worker and Chrome for Testing 158.0.8127.88. Both hosts completed with the same ordered 234 subtest names. Chrome passed all 234; npm passed 148 and failed 86. Those failures stay visible: 75 concern missing namespace lookup methods, four concern element sibling accessors on text or comment nodes, one concerns a missing HTMLCollection global, and six concern ParentNode document or collection behavior. No parser-time execution, frames, asynchronous tasks, or cross-realm exception assertions are required by these fixtures.

The WPT checkout was at `e4262470e942d456c363f674c6b5eec749845aca`. `smoke.json` SHA-256: `8b5fa3a898c3abe0a6ece88e7daba910ed248ddc030f0e262192393ac93eca6f`; it records exact source hashes, both raw outputs, the Chrome executable hash, and the Node version. The local parser addon was `4f7de29ee31a0a31cef3a9f0c60b7ac18d31347ea4cf32d60810dd5231da3a8a`; this hash identifies the binary used, not its build source.

Run `nodes-npm-authored-worker.mjs WPT_ROOT SOURCE` and `chrome-worker.mjs WPT_ROOT SOURCE CHROME PLAYWRIGHT`, then compare harness completion and ordered subtest names and statuses. This targeted smoke does not claim a full battery run.
