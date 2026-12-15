# Native classic compareDocumentPosition fault controls

`harness/dom-wpt/compare-position-classic-fidelity.test.mjs` executes the pinned classic plan for `dom/nodes/Node-compareDocumentPosition.html`. It checks all 1,444 subtest names and their order against the SHA-256 of the names in the saved Chrome 158 report at `docs/evidence/dom-conformance-v0.8.11/rerun-wpt-58472aa49/`; the baseline requires all rows to pass. Three separate injected broken providers turn disconnected, ancestor, and ordered-sibling results into zero. Each run must keep all rows and make at least one assertion fail.

The local run passed using the saved frozen `6b9d26f7e705d4f3e57657ab098cdae950938a18` classic probe, SHA-256 `dcef13a897ff6fad605b4ba9b443fbbe0a955e0607927d7a53d610d069ef0e62`. Its local build provenance is `/private/tmp/dom-current-6b9-build-provenance.json`; dependency and toolchain caveats remain. The test accepts any caller-provided probe and is skipped without `WPT_CHECKOUT` and `WPT_CLASSIC_PROBE`.

The controls check assertion delivery for three broad fault classes. They do not prove parser timing, event-loop or full host fidelity. Results stay provisional.
