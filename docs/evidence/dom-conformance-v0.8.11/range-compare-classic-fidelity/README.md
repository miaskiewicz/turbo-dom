# Native classic Range comparison fault controls

`harness/dom-wpt/range-compare-classic-fidelity.test.mjs` executes the pinned classic plan for `dom/ranges/Range-compareBoundaryPoints.html`. It checks all 9,313 subtest names and their order against the SHA-256 of the names in the saved Chrome 158 report at `docs/evidence/dom-conformance-v0.8.11/rerun-wpt-58472aa49/`; the baseline requires all rows to pass. Four injected faults change a nonzero comparison result to zero for each numeric boundary mode. Two more suppress the errors for invalid modes and different roots. Each run must retain all rows and make at least one assertion fail.

The local run passed using the saved frozen `6b9d26f7e705d4f3e57657ab098cdae950938a18` classic probe, SHA-256 `dcef13a897ff6fad605b4ba9b443fbbe0a955e0607927d7a53d610d069ef0e62`. Its local build provenance is `/private/tmp/dom-current-6b9-build-provenance.json`; dependency and toolchain caveats remain. The test accepts any caller-provided probe and is skipped without `WPT_CHECKOUT` and `WPT_CLASSIC_PROBE`.

These controls check assertion delivery for six fault classes. They do not prove parser timing, event-loop or full host fidelity. Results stay provisional.
