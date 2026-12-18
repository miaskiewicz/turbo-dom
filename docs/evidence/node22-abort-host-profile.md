# Native AbortSignal host profiles

CI uses Node22.24.0. The official macOS ARM64 archive was downloaded and verified against Node's SHASUMS256.txt. Paired controls also ran on Node26.11.0. Full observations, source hashes and archive SHA are in node22-abort-host-profile.json.

Node22 Undici registers Request cancellation as a normal once-only abort event listener. A source onabort handler can suppress it with stopImmediatePropagation, including the Request created internally by fetch. Native Node22 and runtime signals show the same result. Node26 uses cancellation that survives source event suppression. No listener-name detection, caller inspection, native prototype patch or runtime workaround was added.

Native Request also controls source lifetime. On Node22 the source can collect after cancellation, while the Request remains alive; Node26 retains it until Request release. Native Node22 can retain a composite with a non-once listener after abort; runtime composites release it. Tests now measure the native GC control in a separate child that imports no runtime code, then enforce that host's Request lifetime along with unchanged active-work delivery and exact reasons.

Request state during the runtime source event differs as well: runtime composites publish Request cancellation before the source listener on Node26; Node22 Undici follows the composite event later. Runtime dependent/nested signals are already aborted during the source listener on both hosts. Every final Request reason remains exact. The pinned Chrome control is unchanged, and the Node22 host difference is not called Chrome conformance.

Tests retain real in-flight HTTP cancellation and exact Error identity without suppression on both versions. Suppression is checked separately against native controls; private runtime abort algorithms must still run once despite event suppression on both versions. No timeout was raised, no test was skipped, and production source did not change. Both versions pass18/18 focused abort tests and12/12 unchanged abort-runtime.mjs tests.

Commands:

```sh
node --test test/abort-*.test.mjs
node --test test/abort-runtime.mjs
node harness/dom-wpt/native-abort-interop-proof.mjs
node harness/dom-wpt/native-abort-gc-proof.mjs
```
