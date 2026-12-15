# Versioned Chrome profile API

Source: `8d9afe8ec`, rebased onto generated-host stack `7f3c4bcaa` from original profile commit `75a3d940f` on `ce94adfe1`. The integrated base has no Rust crate changes. See [public API and limits](../../../DOM-CONFORMANCE-MODES.md).

The default and explicit latest selection resolve to the recorded Chrome 158.0.8127.88 profile. Explicit major 158 and legacy `chrome-158` resolve identically. Major 159 is unsupported and fails before guest setup. No network lookup or hypothetical 159 behavior is present. Rust retains its two existing public enum variants; a future major needs a compatible representation/mapping update as well as proven overrides.

The required local commit hook used the real Promise host (`TURBO_DOM_PROMISE_HOST_REQUIRED=1`): 2,328 tests, 2,325 pass, zero failures, one skip and two existing TODOs; 100% lines/functions and 97.49% branches. The fresh browser-env library gate passed 1,740 tests, with zero failures and ten ignored tests. The 23 console diagnostics match the prior clean native baseline exactly, including thirteen `namedLookup` teardown TypeErrors; they are not hidden or relabeled.

Focused tests cover immutable metadata, strict validation before input coercion, per-environment/context isolation, reset, derived documents, adoption, real child frames and startup snapshots. Fresh native CLI controls prove actual selected behavior for `chrome` plus `158` or `latest`, with canonical `chrome-158` receipts; unsupported 159 emits a clear error before execution. The core profile/mode/parser subset passed nine tests. The npm-only tokenlist-empty-update decision is covered by the JS profile registry and retains its separate runtime scope.

The final combined full harness passed 838 tests: 573 pass, zero failures and 265 explicit optional skips. The combined required npm gate again passed 2,325 of 2,328 tests, zero failures, one skip and two existing TODOs, at 100% lines/functions and 97.49% branches. An initial restricted sandbox run could not open the existing loopback test server or npm cache; unchanged tests passed with the same local access used by the normal hook.

[Log identities](manifest.json) cover retained gzip logs and their raw bytes. These checks do not replace the WPT battery, establish a new Chrome oracle, or close release host-validation gaps. No remote CI, PR or push was run.
