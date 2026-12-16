# Bounded native assertion delivery repair

Guard source is `4bbd575f1ea5319cf4b041e3bd3e7ea925c035cc`, based on release `fe4dd68ab38f778240c948b154491e3535c6c7c1`. The unit-only classifier compatibility follow-up is `e0bff0e11c9407df8805dfd0a9fb33af8ae0ac28`. That follow-up changes two test files. It does not change the production guard, native inputs or frozen reports.

Twenty former Rust assertion-neutralization escape samples were replayed on the clean guard source. Ten original WPT host routes ran in both `chrome-158` and `spec` modes. All 20 clean baselines remained healthy. All 20 exercised faults were caught. None escaped or remained unexecuted. Original named rows and mode receipts remain in the packet, including the passing rows that the injected fault would otherwise have falsely accepted.

| Check | Result | Scope |
| --- | --- | --- |
| Former escape replay | 20 healthy, 20 caught, 0 escaped, 0 unexecuted | 40 raw original-fixture executions; ten routes, two modes |
| Guard control test file | 21 passed, zero skipped | 20 real native test blocks and one consumer-schema unit test |
| Full scoped harness | 891 total, 592 passed, zero failed, 299 skipped | Final follow-up source; skipped external paths remain unproved |
| Normal hook | 2,436 total, 2,433 passed, zero failed, one skipped, two TODO | Both source commits passed the normal hook |
| Exact runtime coverage | 26,703/26,703 lines; 4,624/4,624 functions; 19,457/19,983 branches | 97.3677626% branches; integer floor check passed |

The requirement registry covers 367 unique source paths (368 selected variants). The remaining 33 selected classic/load variants keep their prior controls. This registry is not execution evidence. This packet does not rerun or certify all 401 variants. The historical full battery and mutation sweep stay unchanged. It does not relabel the old 32 escaped sweep outcomes or claim repair of the 12 npm samples.

The private factory starts before guest code. The exact original helper receives two explicit private publication hooks. The guard keeps the original assertion implementations, wrapper identities and engine roots. It checks 13 deliberate thrown failures and eight registration API identities. The original helper hash, delivered helper hash and factory hash are retained. The WPT fixture assertions are unchanged. Only the empty prefix and exact reviewed `var is_html = true;` prefix are admitted.

This is sampled throw proof and final-state identity proof. Temporary changes restored before measurement are outside it. Registration identity does not prove that every original test body ran. Custom helper families outside the 13 measured helpers are not separately certified. Existing adapted Window and clock classifications remain provisional. The aggregate native test log does not retain every subprocess output; the separate 40-run former-escape matrix retains full raw outputs and payloads.

Four probes were built offline against the clean source and pinned local SDK. Their read-only binary copies remain at `/private/tmp/native-assertion-4bbd575f1-proof/artifacts`. Binary bytes are not embedded. The packet keeps exact build commands, SDK and generated dependency hashes, before/after source hashes and binary hashes. Cargo reused the fresh coordinated build when the final clean dependency copies were validated. The earlier compilation log is also retained.

Normal runtime tests needed the reviewed optional Node 26 host payload `0588fa358e552c98bdc4bd1f49f95fc32a5d4169b29b663894a2839953a0b25e`. It was copied only into this feature checkout as a test dependency. The frozen stock checkout and artifacts were not changed. The packet retains the merged runtime V8 profiles, exact audit and raw process-profile hash list. The original raw process profiles remain local; they are not all embedded.

`packet.json.gz` contains 234 exact UTF-8 files, including raw runs, delivered native programs, controller/preload sources, source patches, logs, build records and coverage data. Forty original generated programs were recovered from reversible instrumentation and checked against the contemporaneous original SHA. The recovery manifest states this derivation. An immutable guard checked all 455 original frozen preflight resources and the four frozen bc12 native artifact hashes after the runs.

Verify the portable packet without running its scripts:

```sh
python3 verify.py packet.json.gz
```

The archive SHA-256 is `dd8b1eeba8f7919f22b4f90816ac3dd9c8455b0e3fd186f8fc9339e70d30e7e5`. `commands.json`, `build.py`, `controller.mjs` and `preload.mjs` inside the packet retain exact invocations. Recorded paths refer to this run. Re-execution needs the same pinned WPT tree and SDK, a checkout of the recorded guard source, matching Node, and the recorded artifact hashes. Keep any replay in a separate checkout.
