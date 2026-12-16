# PI attribute assertion host guard

Source `4127db2d24a5517189dc5b16b9698b61e9e9584d`, based on `1f765b699`. This closes a concrete assertion-delivery gap for one original 755-row source: `dom/nodes/processing-instruction-attributes.html`. Both npm modes are covered. This is not full validation of all 401 host routes.

## Real escape

On the unchanged source, replacing the actual VM `assert_equals` ran 1,200 Chrome-mode calls and 1,224 spec-mode calls. The consumer accepted completion; Chrome-mode raw failures fell from 209 to 193. Replacing all 13 measured canonical helpers just before the original fixture ran made 3,447 calls in each mode. All 755 rows then reported PASS, hiding 209 Chrome-mode and 189 spec-mode failures. The consumer still accepted completion. The fault uses the actual VM execution hook: one target VM call, zero target Node-main calls. The five assertion helpers used by this source are all in the measured canonical set.

The before-run runner inherited an incorrect `sourceCommit:7e825a572` caller label from an earlier template. The original bytes remain unchanged. The actual worktree was created from `9f2377629`; the shared worker matched that base and c566. `caller-label-correction.json` gives the basis and hashes. The correction is not a new execution attestation or historical clean-checkout build claim.

## Repair and controls

One exact source/hash/name entry activates the existing canonical assertion and registration guard. A frozen module holds all 755 original names, including escaped lone UTF-16 surrogates. Those names match pinned Chrome158 and both frozen c566 npm arrays. The shared worker, cohort routes, assertion factory, scorer, strict manifest and WPT assertion bodies are unchanged.

The identical all-helper fault still applies once and makes all 3,447 calls after the repair. All 755 raw PASS rows stay visible, but the result is `harness-error`, completion is null and original completion is retained. The final 11 worker records also cover actual VM/global roots, single-helper replacement, a real registration wrapper called 755 times, dropped output rows tied to the original 755-row hash, and caller-refreshed changed helper bytes. The changed-helper control stops before mode or fixture execution. Healthy final arrays match c566 exactly, including all messages, 209/189 raw FAILs, names and resource hashes.

Strict consumer tests add the canonical receipt only to an explicitly labelled current unit mock. Missing or forged proof still leaves 189 raw failures observed and unscored. Old v3 and frozen reports stay unchanged and unverified. These mocks are not live host proof. Expected-failure classification remains separate from assertion integrity.

## Gates and limits

Final focused tests: 4 pass, zero skip. Strict consumer tests: 16 pass, zero skip. Full enabled harness v3: 1,067 total, 1,055 pass, zero fail, 12 existing optional skips. Required normal hook v2: 2,533 total, 2,530 pass, zero fail, one skip and two existing TODOs; 100% lines/functions and 97.39% printed branches. The final source and 11 actual worker controls have independent source/artifact review clearance.

Failed attempts stay packed. The first inventory write failed on a lone surrogate before registry activation; its purported after-run is retained only as an unmodified-run diagnostic. JavaScript escapes now preserve the exact UTF-16 names. The first new test sent a large output-drop witness at process exit and got truncated stderr; the fixed test uses original row count plus SHA. Full v1 found four stale strict unit mocks. Full v2 had one output-hook EEXIST because two suites shared an output path. Full v3 uses distinct fresh paths and unchanged budgets. Normal v1 lacked an ordinary CSS WASM wrapper prerequisite; the existing root copy was restored before the unchanged v2 hook. No failure log was replaced.

Native parser/CSS/Promise/collection payloads are reused from the frozen c566 build. No new native build, foreign execution, Chrome recording, full 401 battery or complete browser host proof is claimed. Checks are before/final observations with sampled mutations, not continuous whole-body integrity or an arbitrary-code sandbox. The source closure is hash-bound; it is not every external dependency or tool. Power metadata includes only this run's own caffeinate assertion; full unrelated system state remains local.

Run `python3 verify.py --source /path/to/turbo-dom` here. Omit `--source` for packed-data checks only. The verifier reads only. Old c566 reports and counts stay separate historical evidence; a new source-matched full battery is still needed for new aggregate counts.
