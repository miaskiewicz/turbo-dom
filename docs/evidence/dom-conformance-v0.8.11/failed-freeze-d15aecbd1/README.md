# Failed frozen run d15aecbd1

This retains all five raw 401 selections from exact source `d15aecbd1f3fda89920c53a7a4047b7d2c4cc018`. It is a failed historical freeze, not a clean conformance result. Later source fixes are not pooled into it.

| Engine and mode | Complete variants | Host errors | Timeouts | Observed named PASS / FAIL |
| --- | ---: | ---: | ---: | ---: |
| Chrome 158 | 399 | 0 | 2 | 46,651 / 319 |
| npm chrome-158 | 207 | 194 | 0 | 44,826 / 37 |
| Rust chrome-158 | 388 | 13 | 0 | 46,684 / 319 |
| npm spec | 207 | 194 | 0 | 44,859 / 4 |
| Rust spec | 388 | 13 | 0 | 46,811 / 192 |

Observed counts retain unqualified/provisional rows. Missing bodies under host errors are not passing tests. The npm errors share an authored constructor-binding check. Native errors comprise nine helper startup failures, three assertion-proof failures and one classic-evidence failure. Original raw messages and arrays are retained.

The original controller stopped when the npm strict classifier refused missing expected named rows. Its exit code1, zero-byte stdout, stderr, partial summary and command log are unchanged. The fifth Rust spec run was then executed separately with the exact intended arguments on the same clean source and unchanged artifacts. Its command and journal are retained. The Rust strict scorer records 192 EXPECTED FAIL and zero unexpected failures, but `accepted:false` because 13 host errors remain. npm has no valid full strict classification from this freeze.

Chrome comparison has separate qualification rules. npm has 186 matched observations, zero differences, 194 excluded and nine uncomparable variants, plus 43,921 provisional observations. Rust has 1,567 matched observations, zero differences, 15 excluded and 15 uncomparable variants, plus 43,625 provisional observations. These are not WPT pass totals.

Both original Chrome timeout intervals align with four minimal timestamped Mac sleep transitions: a 174-second sleep and a 901-second sleep. Separate isolated replays on the same source and original 15-second budgets complete in 823ms (three rows) and 465ms (75 rows), all passing. Unrelated power activity is excluded from this packet; the full raw power window stays local only. The original full-run timeout rows remain unchanged. The replay keeps full worker stdout, stderr, trace and resource delivery receipts; the original report preserves its own available timeout diagnostics and output byte counts.

Eight artifacts were freshly built, including the default Promise and native collection payloads. Receipts, compiler/header/source hashes, capability controls, source-bound preflight and input closure are retained. Final guards verified clean source, unchanged artifacts/addons and all 455 frozen preflight resource files. Binary bytes are not embedded; the read-only local artifacts remain under `/private/tmp/full-mode-d15aecbd1/artifacts`.

The portable packet contains 65 exact UTF-8 files. Verify it without executing contained scripts:

```sh
python3 verify.py packet.json.gz
```

Archive SHA-256: `2f7f95be7472ac9cf618b066c7cb2e2ce4252861938a2a0681ca98f1f6760237`. Size: 5,009,160 bytes. The original bc12 battery and mutation sweep are also unchanged.
