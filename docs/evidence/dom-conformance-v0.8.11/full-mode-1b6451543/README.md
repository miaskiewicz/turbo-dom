# Frozen 401 DOM WPT runs at 1b6451543

All five runs use exact clean source `1b6451543dafead82ffbbcb1d39d1389dd9cd02b`, the same frozen 401 variants, original WPT assertions at `e4262470e942d456c363f674c6b5eec749845aca`, and pinned Chrome 158.0.8127.88. Later docs-only tip `d399ff3d2` is outside this measured source freeze.

| Run | Complete variants | Raw named PASS | Raw named FAIL | Host errors / unsupported / timeouts |
| --- | ---: | ---: | ---: | ---: |
| Chrome oracle | 401 | 46,729 | 319 | 0 / 0 / 0 |
| npm Chrome mode | 401 | 46,729 | 319 | 0 / 0 / 0 |
| Rust Chrome mode | 401 | 46,729 | 319 | 0 / 0 / 0 |
| npm spec mode | 401 | 46,856 | 192 | 0 / 0 / 0 |
| Rust spec mode | 401 | 46,856 | 192 | 0 / 0 / 0 |

Raw pairing uses variant, exact subtest name and same-name occurrence index. Both Chrome-mode candidates match all 47,048 oracle statuses, with zero different, missing or extra named observations. This includes 319 shared WPT failures and provisional hosts. Equal raw statuses do not prove complete browser parity.

The qualified comparator separately counts npm 186 matches and Rust 1,686 matches, with zero qualified differences. npm retains 45,141 provisional observations; Rust retains 43,641. Both have 15 uncomparable variants. The full category counts remain in the reports. Do not combine these counts with raw WPT PASS/FAIL.

Both strict scores retain 192 raw failures as failures. The exact current-standard manifest classifies them EXPECTED FAIL: 189 processing-instruction disputes, two click event type cases and one MathML relList case. It reports zero unexpected failures, unexpected passes, unverified cases or unscored observations. This is classification, not a rewrite to PASS. Strict results do not depend on filtering Chrome failures.

This freeze includes the later exact takeRecords, canceled-event, generic eventPath, authored createDocument and PI attribute assertion guard changes. Their claims remain scoped to their exact routes and controls. The earlier `5dc23323e` and `c5668256d` archives stay separate and unchanged.

Before the battery, the full enabled live harness passed 1,067 tests: 1,055 PASS, zero FAIL and 12 optional skips. Its exact invocation and full log are retained. The first gate at default parallel scheduling had two native Range baseline deadline failures at the fixed 12-second limits. Its original command and log remain separate. The whole unchanged-source gate then passed at test concurrency two, with localhost permission. Scheduling changed; no test or timeout budget changed. This does not rewrite the first failed gate or establish its cause. The battery then rebuilt all eight artifacts and used default qualified native Promise and collection hosts with no opt-in override. Each native payload has its own new build receipt. Source/build/dependency inputs, four installed addon hashes, all eight retained artifact hashes, pinned browser hash, resource closure, exact commands, mode/frame receipts, adapter observations, raw reports and journals remain in the packet.

The process used `/usr/bin/caffeinate -i`; no persistent power setting changed. Runs were sequential, with competing heavy jobs held. All original 401 rows and journal footers remain unchanged. The final live guard checks clean source, all tracked build inputs, installed addon hashes, eight artifacts and 455 WPT resources.

`packet.json.gz` is a deterministic UTF-8 archive. Binary payload bytes are excluded; their hashes, build receipts, commands and input provenance are included. `verify.py` checks the closed file list, report/journal equality, source/mode, named counts, raw pairing and analysis records without needing the original machine. Run:

```sh
python3 verify.py packet.json.gz
```

The archive also retains the live identity verifier and raw-pair reproduction code. Their original absolute paths document the run; replaying the live checks requires remapping those paths to equivalent retained inputs.

Host proof remains bounded and provisional where stated. Assertion checks cover selected helper failures, registration identities and sampled/final-state observations. They are not exhaustive sandbox or continuous whole-body integrity proof. Prior failed freezes and mutation sweep counts remain separate historical evidence.
