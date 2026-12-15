# Native classic OpaqueRange fixture: fault controls

`harness/dom-wpt/opaque-classic-fidelity.test.mjs` executes the exact pinned `dom/ranges/tentative/OpaqueRange-unsupported-elements.html` classic plan. Its baseline has one passing WPT row. Fifteen separate runs replace `createValueRange` with a broken provider for exactly one unsupported input type; each yields that same WPT row as a failure and names the selected type. The test keeps original fixture and helper bytes pinned by `nativeClassicPlan`; the deliberate fault is a separate injected script used only by the control.

The local run used the saved d365 classic probe, SHA-256 `938106a8974aa6ef0133e65e3d7f73f7b05071878f1f2553f1d11bc274c53aa2`, and passed all controls. The probe was not built from the current release, so this is not current-build certification. Run it on a fresh probe with `WPT_CHECKOUT` and `WPT_CLASSIC_PROBE` set. The test is skipped without those inputs.

The source uses fresh detached documents and does not read the outer parsed tree. This check establishes assertion delivery for the listed types only. It does not prove parser timing, event-loop or full host fidelity; results remain provisional.

The same controls also passed against the saved frozen `6b9d26f7e705d4f3e57657ab098cdae950938a18` probe, SHA-256 `dcef13a897ff6fad605b4ba9b443fbbe0a955e0607927d7a53d610d069ef0e62`. Its local build provenance is `/private/tmp/dom-current-6b9-build-provenance.json`; dependency and toolchain caveats in that provenance still apply. This does not certify future builds.
