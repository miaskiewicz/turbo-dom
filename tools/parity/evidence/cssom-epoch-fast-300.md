# CSSOM epoch fast-call candidate (#300)

Status: local review candidate; no performance or release acceptance claim. The production changes in `browser_env.rs` and controls in `perf_gates_tests.rs` are based on `05a0cd3c69a2a5dd3bb39d73caa1cabf4db8bd3e`. The opt-in host-only native entry profiler was committed as `32b1e7b20c40162ca58d4f9781d55305e522b411`; downstream profile documentation is in `feebe36e727fdfe178307dc629c309b28258f6ba` and `8f7139e017966f873b7034e98e4ca8c190fc6f2f`.

## Consumer evidence

The diagnostic profiler counts callback entries, not elapsed time. Callback layers can overlap, and instrumentation alters timing. The origin/main turbo-test payroll run passed 2,360 files / 38,445 tests with one skipped; `cssom_epoch` recorded 1,629,851 slow entries. The UI run passed 485 files / 7,526 tests; `cssom_epoch` recorded 718,229 entries (rank 15). These establish a real candidate, not a speedup.

- `.evidence/chrome158/downstream/payroll-origin-main-native-counts.json`: SHA-256 `003efb051b5f899af8c8f2075ab654b58a8bfe814d03763baba0391bf697498e`.
- `.evidence/chrome158/downstream/ui-origin-main-native-counts.json`: SHA-256 `4ad5b0c3b8d971aa30bce9abec5b213a6823f3701542ebfd369008cecb2bad6e`.

## Initial single-epoch candidate and measured controls

The private captured `__cssomEpoch` gets a zero-argument Fast API overload returning the same `u64 as f64` value as the slow callback. The shared lifecycle retains owner pinning, exception handling, termination checkpoints, custom-element reactions, mutation/media flushing and reconciliation. Extra arguments take the slow fallback. The overload is registered through the existing template mechanism so snapshot external references include its static descriptors. The profiler has a separate fast-entry label.

All tests below used the locally built macOS arm64 SDK: archive SHA-256 `c0fb08bd40b347ae58583c420193c9a1ef990221c58592d53b796fd2584d1665`, binding SHA-256 `d9bd6f77bfcfc6910c68c13c6894b55c4f11773888a4fd786045a6de1fa055c0`, both supplied to the build. Logs are preserved under `.evidence/chrome158/`.

- Default-feature library suite: 855 passed, 0 failed, 6 ignored; `cssom-fast-full-lib.log`, SHA-256 `0bbc782dd76a4cdbbf14495abf424b2ecf9f1113e01e934b2ba0f4dd011962c9`. This ran before the GC control was added; production candidate code was the same.
- Snapshot-enabled focused `cssom_epoch` tests: 2 passed; `cssom-fast-snapshot.log`, SHA-256 `c06dcce8fb24b43afa5b5233e2c1db5847209723039ca7d39989470f9ccd750c`. This also predates the GC control. Tests compare slow and optimized lifecycle/number and function behavior, exercise fallback and termination checkpoints, and verify actual optimized `getComputedStyle` use.
- Final targeted GC control: 1 passed; `cssom-fast-gc-control.log`, SHA-256 `9d2c53b811fa299fff9e80c9158c7ffc5833ab2fec8c07826e36860f040329e3`. Slow, optimized and extra-argument fallback paths exercise a foreign document/node, reaction-triggered GC and weak handles. The handles remain live during the reaction and clear after the call and bounded collection. The extra argument's conversion trap is not invoked.
- `git diff --check` and `rustfmt +stable --edition 2021 --check` on the two modified Rust files passed.

The GC control demonstrates survival and later collectability with genuinely weak handles; it does not prove that the explicit owner pin alone, rather than other receiver-graph reachability during the call, caused survival. It is a macOS arm64 result, not a cross-platform proof.

The final candidate's `host-internals,test-support` library suite passed 908 tests with six ignored (log SHA256 `76f6068e02a5ac9c2dbaa0a6a407a2b04b812da5ee8d43aba8f999ac1f6d6f5c`). Snapshot installation passed all three CSSOM candidate controls, including forced GC (log SHA256 `c9e7012f7d88035a6a1669d9f615f1f23f66fe2381c873d4340c94b8cf77a1a2`). All-target Clippy with those features and warnings denied passed (log SHA256 `95907cc9cbae1734b1f077c58c491512218e296e25835fe642b80a4f215ea347`). The raw logs are under `.evidence/chrome158/` as `cssom-fast-host-final.log`, `cssom-fast-snapshot-final.log` and `cssom-fast-clippy-final.log`.

## Three-epoch candidate follow-up

The uncommitted candidate now independently registers fast calls for `cssom_epoch`, `style_state_epoch`, and `cssom_structure_epoch` with the shared lifecycle and separate counters/descriptors. The earlier logs above describe the earlier single-epoch candidate only. All final three-epoch gates below used the same pinned SDK archive and bindings with both hashes set, and host-internals/test-support enabled.

- Initial focused run: 8 passed and the structure-epoch real-workload fast-entry assertion failed; `three-epochs-focused.log`, SHA-256 `66ae8fc51aa1cdcd813c768b187ed9fed79a68780a6650ae77f9344f5e6eb1f7`. Cached computed-style reads did not reach the sheet-entry build where the structure epoch is read. The test workload was changed to invalidate stylesheet declarations and exercise sheet rebuilds; the failure receipt remains intact.
- Final focused normal run: all 9 lifecycle, weak-owner GC, fallback and actual computed-style fast-entry controls passed; `three-epochs-focused-retry.log`, SHA-256 `5f3073fa7b8e597fba6e6e03b568ca263b693109f980e332bb8b75df999c0692`.
- Final focused snapshot run: all 9 passed; `three-epochs-snapshot.log`, SHA-256 `705fcea5ff451ed067640ac27ad8feaa99285e2be15e9e02ef0ed84d573d63dc`.
- Final host-feature full library suite: 914 passed, 6 ignored; `three-epochs-host-full.log`, SHA-256 `86e06a525f22ff03adcd8d8f93435763ee408e903e8835cf0e26699afeec8634`.
- Final all-target host-feature Clippy with warnings denied passed; `three-epochs-clippy.log`, SHA-256 `200bc619fd8fdae10678c16ac1d0df3a0ea4bba3bb174359bade43cf46f88d7b`.
- Linux arm64 host-feature library suite, using the locally built and hash-pinned Linux SDK: 913 passed, 6 ignored; `linux-arm64-browser-env.log`, SHA-256 `049db42f3023a284ebf0711bb5ce6fd1b705961b55d83089e3bd4c640a72751e`. This took 953.24 seconds. Linux consumer performance and full snapshot gates remain separate.

The final focused snapshot run does not replace a complete snapshot suite; these producer tests do not establish consumer speedup or platform parity. The same GC causality limitation described above applies to each candidate.

Additional foreign-document extra-argument controls passed for all three epoch
callbacks in ordinary and snapshot modes. They verify the slow fallback entry,
forced-GC survival during the reaction and later collectability. The log SHA256s
are `a736629867da18c86cbba1a96ad7657e422b8f6aa9af3755ca2a9e70e72d072a` and
`ecd70ec4a13ac5d15832eec5f768808e02bea35aa759edc308aa374834a3495c`.

## Remaining gates

- Run the complete final-candidate default and all-feature combinations and full snapshot suite; complete required coverage and complexity gates without weakening floors.
- Collect actual downstream fast-entry counts after installing the candidate, with the diagnostic feature enabled. Validate complete real-consumer correctness; distinguish producer tests from downstream acceptance.
- Compare matched, non-instrumented payroll/UI workloads against the same baseline in a coordinated quiet window, with repeatable paired timing and reported variability. No speedup has yet been established.
- Validate Linux SDK/runtime ABI and behavior with the actual built engine; the macOS result cannot establish Linux parity. Windows SDK validation and release distribution are deferred at the user's direction. Complete Chrome oracle, render/mutation and network parity gates separately before claiming broad acceptance.
- Review the final diff and ownership/fallback semantics, then commit only after the required gates and performance evidence are assessed.

## Independent nodeType control

The separate Stable collector recorded 24 cases from Chrome 158.0.8127.88
(V8 15.8.62.31). The unmodified receipt is preserved at
`.evidence/chrome158/node-type-stable-control.json` and as
`crates/turbo-dom-browser-env/src/node_type_chrome158_0_8127_88.json`, SHA256
`b23cd0294cc0205d64a8bcef642a0f559efa9fa147381f90ac2da0ccc39288ae`.
The first sandboxed browser launch aborted before recording; its retained log
SHA256 is `6b1036e2dcb2e76e346434f6d4dab0c29070b4ae67e3888478eb6bfad60b6dbc`.
The Chrome receipt was compared against the actual macOS V8-backed browser
environment in two independently installed same-origin contexts: all recorded
values matched. The successful `node-type-independent-context-retry.log` SHA256
is `0a1635654a252110fcea152449cd93968e5557b01ac3bc7dafe1cf0149d3c17d`.
The first independent-context attempt used different security tokens and failed
with `TypeError: no access`; its retained log SHA256 is
`8b03b340dfaf7c2d668bd841b34b1ff63a9007e17525b69680e9e30d5403d488`.
This comparison precedes the nodeType shortcut candidate.
An initial browser-env comparison compiled and failed before reaching the
comparison because its iframe bridge lacked the expected constructor;
`node-type-engine-baseline.log` SHA256 is
`db030792ef57500c19f760e9936b0656a9702e9b592b8f175f873744df0e08a4`.
The bridge's missing child-realm `Node` constructor is a pre-existing iframe
parity gap. The full nodeType result comparison did not execute. A separate
independent-context diagnostic cannot establish iframe parity.

An uncommitted nodeType shortcut subsequently matched the complete independent
context control and passed four focused controls on macOS, both with ordinary
installation and `TURBO_DOM_SNAPSHOT_PATH=1`. The logs are
`node-type-candidate-differential.log` SHA256
`ef6c77efe8e49f870d597c15752dbe971ee388f31a9cd6a40bcf0260d4d69572` and
`node-type-candidate-snapshot.log` SHA256
`4aa404edb31618f59ac5bab635f0d203a52bb2cc781e21822da8931bc3197fc4`.
The earlier focused run failed because it incorrectly expected method-only
termination checkpoints on an accessor; `node-type-candidate-focused.log`
SHA256 is `38581b06c8711c59935fab2144ee5d987a1e0ec41e115c1e36f1e24220b71f00`.
Accessor-specific differential checkpoints replaced that assertion. After adding
the queued mutation/reaction and weak-owner collection comparison, five focused
controls passed in ordinary and snapshot modes. Their respective log SHA256s are
`b385bb1c0e467ab29788f69f618cda5cc7d91c52ccb341ef572f05075d78a9cc` and
`7ab409c3cebeee166e46b9e152a79071449fea92aac8b4c849ee624cf1b2a3cb`.
The weak handles prove survival while referenced and later collectability, not
forced collection during the callback. The full macOS host-feature library suite
passed 919 tests with six ignored (log SHA256
`9da461aff80bfa4c1cc6aac51964b18870daf4ec33643c4ef72dac43fb41a127`), and
all-target Clippy with warnings denied passed (log SHA256
`9dc8dac72f7aaddcbebac5a6035f41bc371071660736f1897508068f5025156f`). Linux,
remaining feature suites and matched performance remain outstanding for this
shortcut. The complete host-feature snapshot suite also passed 919 with six
ignored (log SHA256
`b557203133ffe23d9926825913e6a08870975eb26d018315d9c8ce8d06b262b0`).
The frozen candidate also passed all five focused nodeType controls on Linux
arm64 using the pinned locally built SDK; its
`.evidence/chrome158/linux-arm64-browser-env.WlrRo1YU/focused.log` SHA256 is
`a685a3d7a04c141af0e349959689bffb6ab8375754a3b6009c41893d802f57b8`.
The full frozen Linux candidate host-feature suite passed 918 tests with six
ignored in 520.68 seconds; `full.log` in the same directory has SHA256
`b91744991fd2a0d7b1ad98500f16eb9b23e08f2b4da61ab3ea7054d1f887f0de`.
The subsequent collection-record prototype was not in that frozen source.

The non-instrumented combined epoch and nodeType downstream candidate was built
from the isolated turbo-test v0.8.7 checkout. Its binary
`.evidence/chrome158/downstream/turbo-test-node-type-candidate` has SHA256
`1bbe86eb3c7cf6c91f196d5653e36eae2fca71b53e9188b42bf815ba4da7ea80`;
the producer diff used for the build is preserved as
`node-type-epoch-combined-candidate.patch`, SHA256
`7e7551f3cd5e6f753498076d8f2b7641b4e891ad004b6349b6b0ed034f0d23c1`.
This is a build receipt, not downstream correctness or performance acceptance.
