# Scoped mutation sweep after frozen bc12ae6ec baseline

All four full 401 batteries and the fresh Chrome oracle finished and were archived first in commit `33db224dd`, folder `full-mode-bc12ae6ec`. This sweep then used a separate clean checkout of `bc12ae6ec3988a9a7b1d0eb2c55c0d9cb55a2530` with the same readonly, source-matched addons and four native probes. The original source, original WPT checkout and saved baseline remained unchanged. This is sampled control evidence, not certification of every route or all 401 fixtures.

| Control scope | Cases | Caught | Escaped | Unexecuted |
| --- | ---: | ---: | ---: | ---: |
| consumer-only | 0 | 0 | 0 | 0 |
| custom-fixture-host | 4 | 4 | 0 | 0 |
| original-wpt-host | 230 | 155 | 32 | 43 |
| original-wpt-host-supplement | 94 | 86 | 0 | 8 |
| resource-integrity-only | 92 | 72 | 20 | 0 |

| Original-WPT host fault | Caught | Escaped | Unexecuted |
| --- | ---: | ---: | ---: |
| collapse-positive-timers | 36 | 0 | 10 |
| drop-dispatch-callbacks | 23 | 0 | 23 |
| drop-mode-proof | 46 | 0 | 0 |
| drop-test-registrations | 38 | 0 | 8 |
| neutralize-assertions | 12 | 32 | 2 |

All 32 selected host escapes exercise neutralized assertion functions while the original rows still report pass. They expose limits in the sampled host assertion checks; they do not change the baseline WPT tallies. Thirty-nine unexecuted faults lack an application/exercise witness; four have runtime/infrastructure exits that are not automatically called caught.

The original frozen selection has 401 source/URL pairs and 1,604 candidate variant-mode slots (npm/Rust × Chrome/spec). Original-WPT host controls sampled 46 exact slots; 1558 slots remain unexecuted for that scope. Resource-only controls sampled 46 slots; 1558 remain unexecuted there. Supplemental named original-host controls sample 10 further exact slots; the union samples 56 slots and leaves 1548 unexecuted. Each slot and all 46 actual-worker/mode groups retain explicit control IDs and results in `mutation-sweep-report.json` inside the raw archive. A sample for one worker does not promote its other variants.

The resource set runs 46 positive private WPT closure copies and two negative copies per sample. All positives preserve original named test statuses and genuine mode receipts. Removing `testharness.js` with the expected entry removed is caught in all 46 cases. Appending a comment to the private helper and deliberately refreshing the caller-supplied expected hash is caught by 26 worker pins and accepted by 20 workers. Those 20 are escapes at the isolated worker boundary; they do not prove a bypass of the original pinned resource preflight. The frozen original ledger differs from those private modified copies. No DOM semantic claim follows from these resource tests.

An initial smoke and an earlier host measurement packet remain separate and unpooled. The ten initial smoke raw paths were reused before the final run; their original raw bytes are unavailable and their referenced hashes no longer match. That smoke is diagnostic metadata only and contributes no proof or tally. Selected final and repaired raw hashes do match. A later npm-only repeat corrected the control runner to follow production resource-enforcement rules and bind its callback witness to the actual Script-this. The combined tally selects one version of each source/mode/fault case and records its input version. No product source changed for that repair.

The initial resource classifier missed two explicit `reviewed observer async helper changed` rejections. Both raw outputs and the original packet remain unchanged. `classified-records.json` records those two witnessed classification changes and input hashes. No runtime was rerun to relabel an outcome.

The separate named supplement has 94 original-host attempts (86 caught, eight unexecuted because the frozen handleEvent-lookup baseline has nonpass rows), plus four caught custom native timer mutants. Those custom cases attach to no frozen slot. Supplement capture retains full preload text/CAS files, frozen enclosing test sources and actual raw case indices, but lacks ephemeral OS preload filenames/PIDs. It stays separate from the main 230. Fourteen integrity-only/synthetic/rejection-only cases remain excluded diagnostic metadata; 28 passing enclosing tests per mode are not used as mutation counts.

Every main live mutant keeps its operation, exact source/URL/worker/mode, positive result, execution inputs, raw output witness and caught/escaped/unexecuted outcome. Custom fixtures and consumer-only mutations remain separate. A test-process pass or source inventory is not counted as an independently caught live host mutant. Unsupported optional npm Observable baseline routes are not enabled or promoted by this sweep.

`raw-files.json.gz` is a JSON map of relative filenames to exact UTF-8 bytes. Native binaries are not committed; their hashes and readonly baseline copies are retained. The archive keeps source/WPT identities, the full mapping, representative positives, controller input packets, raw outputs and classification decisions. Scripts retain the exact recorded local paths; reproduce in a fresh checkout of the exact source, verify the recorded artifact hashes, and adapt only local checkout/output/WPT/artifact paths in separate copied scripts. Use the same frozen selection and original resource hashes. Commands and injected payload/source hashes stay in each control packet. Run `python3 verify.py` for byte and saved identity checks without executing hosts.
