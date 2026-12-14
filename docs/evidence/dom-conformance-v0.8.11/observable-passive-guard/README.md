# Observable passive callback guard

This restores the existing frozen `observable-event-target.window.js` WPT pair. The exact-source guard routes the passive subscriber assertions through `test.step_func` and requires exactly one subscriber call. It does not provide or replace `EventTarget.when`. Controls using the pinned WPT harness on both npm and native show that suppressing the callback and swallowing a failed subscriber assertion both fail the test; a delivered passive callback passes. Test-only stubs model those three conditions. Changed source, harness, reporter, resource closure or admitted npm plan are rejected.

The npm, native and Chrome runs have the same two subtest IDs. Chrome 158.0.8127.88 passes both; npm and native report both as failures because `when` is absent. Local outcomes remain provisional. The native run used `/private/tmp/turbo-dom-wpt-target/debug/examples/wpt_document_probe` SHA-256 `d8d94ec00e8e89827178356f5cf19ca8c2f92f23e7621b46f74e81dda3b41f47`; its build source is unverified, so this is not final release evidence. Chrome binary SHA-256 is `61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`.

Saved result SHA-256:

- `observable-guard-chrome.json`: `abeeec9117575fa64065994397271084aa0ec0e7a58ff27970b10858438742d5`
- `observable-guard-native.json`: `331a8faa199d04825c054352be0d941cffb5828638b9fca072f285dd23068212`
- `observable-guard-npm.json`: `b58d017d9c46cd7dd7ef457a50ced76c380d6460f698a975e3a8e59f302a832d`
