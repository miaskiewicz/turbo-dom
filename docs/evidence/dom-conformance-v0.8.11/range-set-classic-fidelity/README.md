# Native classic Range-set fault controls

`harness/dom-wpt/range-set-classic-fidelity.test.mjs` executes the pinned classic plan for `dom/ranges/Range-set.html`. It checks all 10,920 subtest names and their order against the SHA-256 of the names in the saved Chrome 158 report at `docs/evidence/dom-conformance-v0.8.11/rerun-wpt-58472aa49/`; the baseline requires all rows to pass. Two injected faults disable `setStart` or `setEnd` only on cloned ranges, preserving fixture setup. A third makes `comparePoint` return zero after its normal validation. Each fault must retain all rows and make at least one assertion fail.

The local run passed using the saved frozen `6b9d26f7e705d4f3e57657ab098cdae950938a18` classic probe, SHA-256 `dcef13a897ff6fad605b4ba9b443fbbe0a955e0607927d7a53d610d069ef0e62`. Its local build provenance is `/private/tmp/dom-current-6b9-build-provenance.json`; dependency and toolchain caveats remain. The test accepts any caller-provided probe and is skipped without `WPT_CHECKOUT` and `WPT_CLASSIC_PROBE`.

These controls check assertion delivery for three fault classes. They do not prove parser timing, event-loop or full host fidelity. Results stay provisional.
