# Native named-global and Range assertion host proof

Source: `72165ada126d239dcccb457d66e4c7572287cbfa`, clean for the final replay. This packet covers the 13 native host errors found in the frozen `d15aecbd1` Chrome-mode run. It does not certify the full 401 adapters. Their provisional status stays in place.

## Result

| Native mode | Variants | Original WPT rows | Raw PASS | Host errors |
| --- | ---: | ---: | ---: | ---: |
| chrome-158 | 13 | 57 | 57 | 0 |
| spec | 13 | 57 | 57 | 0 |

All 26 final raw worker outputs pass the actual `prepareBatteryReport` checks with resource enforcement. All 114 original rows stay intact. The saved source and fixture hashes bind the exact WPT revision `e4262470e942d456c363f674c6b5eec749845aca`. Each native process emits the actual matching mode receipt.

## Fix

Nine startup errors came from parsed elements with `id="test"`. Native Window named properties exposed real Elements before the harness. The guard now accepts only captured inherited data bindings whose values pass captured native Node, Element and Document operations. The exact node, ID, owner document and descriptor must still match before harness startup. Functions, getters, fake nodes, removed nodes and changed IDs fail closed. Canonical harness publication must then replace the named binding.

The radio move fixture defines its own `setup(t)` helper. Its exact full script hash selects a distinct native capture. The actual helper must match its exact source, function prototype and descriptor flags. The consumer permits that capture only for the exact file and resource hash. Skipped authored evaluation and other registration replacements reject. All other registration names keep their strict identity checks.

The two shadow Range variants lacked the canonical assertion receipt. The Range executor now measures it before scripts, keeps its existing load proof and nine failed assertion rows, and rejects bad canonical proof at the worker boundary. Captured stringify and null-prototype report/proof objects block inherited `toJSON` forgery of the private receipt. A native worker fault outside the old nine assertion families rejects while retaining the original rows. This is not a claim that every mutable WPT result object is hardened.

The XML classic error had the same named-node startup cause. Its actual full-consumer replay now includes the required contextual-fragment evidence.

## Checks

Final live controls: 10/10 pass, zero skip. They include both-mode replay of every repaired route, named-node faults, registration faults, skipped authored evaluation, load/assertion faults, a live serializer-hook attempt and actual worker rejection. Existing native assertion controls: 21/21 pass. Existing Range controls: 9/9 pass. Bounded consumer tests: 85 pass, zero fail, four explicit optional skips; those Range paths were then run with their real prerequisites.

The required normal commit hook passes: 2,514 total, 2,511 pass, zero fail, one skip and two old TODOs. Runtime line/function coverage is 100%; branches are 97.38%.

## Source and native binary

The packet keeps a self-contained snapshot of 465 source files at the cited source commit. The native document probe is reused from the clean `d15aecbd1` build. Its SHA-256 is `c0812da3354283d94813927cf8833160c28a16ea77bf3894280237ed3483e426`. The native Rust/Cargo/crate inputs have no changes between that build source and the host-fix source; the optional Git check verifies that relation. The original build receipt is retained. No fresh native build or Chrome process was run for this packet. No new platform or Chrome parity claim is made.

`original-errors.jsonl.gz` keeps the 13 original journal lines verbatim. `final-replays.json.gz` keeps the final clean-source worker outputs. The shared assertion factory, old captured fixture and original WPT assertions were not changed.

## Failed and intermediate work

All saved experimental logs remain. The first new controls exposed a named-binding disappearance gap and two test expectations that counted host assertion rows before splitting them. Later controls close that gap and use the existing splitter. A consumer run first lacked local runtime payloads. An intermediate full harness run had three unrelated baseline failures: two scoped Node identity checks and one static capability-factory audit. That run does not support a green full-harness claim. Those full dirty source trees were not retained, so intermediate logs are diagnostic only.

A post-check mistakenly read intermediate v4 raw receipts after the native capture had changed. The final guard correctly rejected the old radio capture. Its failed log stays here. The corrected v7 final consumer check passes. The later full 401 run and its new builds are a separate measurement.

## Read-only verification

Run `python3 docs/evidence/dom-conformance-v0.8.11/native-assertion-startup/verify.py` from any checkout or extracted packet. This needs only Python. It checks packed/raw hashes, the source snapshot, all route/resource pairs, raw rows, mode receipts, retained logs and the original build receipt.

Add `--source /path/to/repository` to compare with the cited historical Git object and native input diff. It checks that source commit, not the current HEAD. Add `--binary /path/to/wpt_document_probe` to hash the reused binary. No test process, build, browser or network call runs.
