# npm takeRecords script checkpoint control

At WPT revision `e4262470e942d456c363f674c6b5eec749845aca`, Chrome
158.0.8127.88 and the npm checkpoint host report the same three subtest IDs and
all pass. npm remains provisional: the document is pre-parsed, the VM global is
separate, harness output is suppressed, and WPT timers are held until scripts
finish. The worker drains Node microtasks between the fixture's exact classic
scripts. Its nested microtask and timer order matches the pinned Chrome control
in `harness/dom-wpt/takerecords-checkpoint-chrome158.json`.

`broken.json` records a separate run with an observer that wrongly queues an
extra callback. The `unreachabled test` subtest fails before the next script
calls `done`. This is the false pass the old host missed. The worker checks this
sentinel on every execution and records both checkpoint and sentinel evidence.
Old npm reports without those fields remain unverified. Changed source, helper
or harness bytes are rejected; later script and timer errors retain prior results.

The npm result was recorded from a dirty working tree. Its parser and tracked
diff hashes are in the report; binary-to-source identity is not proven. File
SHA-256 values:

- `npm.json`: `75f699c924e2e6f7e2fba439643c46f77120bce435734f33868c66fb4b7449b3`
- `chrome.json`: `57ede399cdf01a09f4f1719f404386101bfda3a5891b7fd14ed96ee66a46bf83`
- `broken.json`: `d93dffe9622b31e93d2f68e6f78756398cb8f119318693aae060d87ee629c779`
