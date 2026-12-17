# Five DOM WPT runs on 6d5ab1f1f

All five lanes completed all 451 variants on `6d5ab1f1fe56132f52de94fc039cb0deda6622e2`. No executed lane reported a timeout, harness error, unsupported outcome or incomplete variant. Fresh preflight verified WPT `e4262470e942d456c363f674c6b5eec749845aca` and all 588 resources. Each lane recorded 52,537 named subtests; the added 50 variants yielded 5,489 passes in every lane.

| Lane | Raw pass | Raw fail | Review |
| --- | ---: | ---: | --- |
| Chrome 158.0.8127.88 | 52,218 | 319 | 192 exact reviewed conflict signatures; 127 other WPT failures |
| npm Chrome mode | 52,218 | 319 | All 451 named status/resource sets match Chrome |
| Rust Chrome mode | 52,218 | 319 | All 451 named status/resource sets match Chrome |
| npm strict | 52,345 | 192 | All 192 exact expected signatures; zero unexpected failures/passes |
| Rust strict | 52,345 | 192 | All 192 exact expected signatures; zero unexpected failures/passes |

No adapter guard failed. Conservative comparison classifies 436 variants as comparable and 15 as uncomparable per default engine. Virtual clocks, staged frames, split Window environments and lifecycle simulation remain host limitations. Status agreement is not a full browser-fidelity or normative DOM-coverage claim. Historical Chrome comparison matches 318 failure signatures; one XHTML clone assertion contains its ephemeral loopback port. Raw messages remain unchanged.

The controlled build used two jobs, an isolated copy-on-write target cache and existing V8 SDK. Exact inputs, commands, binary hashes and raw reports/journals are retained. The source closure before and after execution is identical: 6,713 tracked files, 21,733 npm entries and both generated crate trees. No cold-build or fully hermetic attestation is made.

The initial matrix attempt could not open its localhost server inside the sandbox. It was stopped after 186 Chrome harness-error records, all `listen EPERM`, with no remaining child. That evidence remains under `matrix-sandbox-blocked/` and `sandbox-attempt.json`. The complete successful matrix was rerun from fresh preflight with granted localhost/Chrome access, the same source, inputs and budgets. No failed test was hidden or timeout widened.

Release HEAD moved to `78b62a5864760db3fd3f43480890382489da5293` during this run. Its ten changed files are oracle collector CLI plumbing and metadata pins. Production, the 451 selection and execution harness remain byte-identical; fixture observations and registry semantics match after removing only the specific changed digest fields. `release-equivalence.json` records exact hashes. This later revision was not rebuilt or executed here.

Run `node verify.mjs` to verify the compressed packet and every embedded entry, raw report/journal equality, frozen selection/resources, named status parity and each reviewed strict failure by variant/name/status/message hash. The verifier checks retained evidence; it does not rebuild or execute Chrome. No download or live repository file is needed. The original before/after summary receipts, decompressed manifests and original compressed manifests have distinct paths. The verifier checks the result receipt hashes and each summary-to-manifest link. The standalone strict fixture is byte-identical to the tested ledger and is checked against the embedded tracked-source manifest. Tampering controls reject changed packet, manifest and strict fixture bytes before accepting the restored files.

The embedded `tools/result.json` is the audited summary. The tools and raw logs include the failed sandbox attempt separately. No source mutation, PR or remote CI was used.
