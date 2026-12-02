# Third-round integration review

Reviewed accepted source `402e2eb4f96387237f9f945d80f5d82aeb517248` in an
independent clone, `/private/tmp/dom-review3-integration`. No confirmed production
defect was found in this bounded review. No production source changed.

## Extra executed controls

- `node tools/parity/review3-integration/integration.mjs`: 49 assertions passed.
  The same parsed HTML is installed concurrently into two independent URLs, for
  both JS and Rust CSS selections. Controls combine first-base freezing, history
  changes, connected shadow base refresh, label shadow isolation, cross-document
  label adoption, reset and installed-global restoration. The Vitest adapter's
  setup/teardown entry point is also executed directly.
- `node node_modules/jest/bin/jest.js --config tools/parity/review3-integration/jest.config.cjs --runInBand`:
  one new actual Jest adapter test passed. It combines installed-global identity,
  history/base refresh and closed-shadow duplicate-ID label association.
- `node --test test/label-association-round2.test.mjs test/url-properties.test.mjs`:
  34 existing focused tests passed, including immutable Chrome probe/hash checks.
- `node scripts/check-css-host.cjs`: passed after copying the complete supplied
  artifact assembly. The CSS native addon SHA-256 is
  `9b744c6cbee979cced09df95f8cc19f1c0b02b15ee1b0fc2c4fd2bba90544f80`,
  matching the earlier receipt. Payloads were copied from
  `/private/tmp/dom-593-integration/worktree`; this review built no artifact.
- `npm pack --dry-run --ignore-scripts --json --cache /private/tmp/dom-review3-integration-npm-cache`:
  136 files enumerated; changed runtime files, environment adapters, parser WASM,
  native CSS payload and shared CSS loader were all included. This is an inclusion
  check, not execution from a packed installation or release acceptance.

The initial private Jest control incorrectly expected ordinary shadow insertion
without a base to refresh the frozen base. The existing #593 contract requires a
base lifecycle boundary; the corrected control inserts a shadow base, matching
the existing immutable observations. It passed. This was a test expectation
error, not a reproduced production defect. An initial CSS host preflight also
failed because this review had not copied the ignored shared `css-wasm` directory;
copying the supplied complete assembly resolved it without source changes.

## Evidence boundaries

A recursive Python literal `include_str!`/`include_bytes!` scan of browser-env
`src`, `tests` and `examples` checked 876 references: all resolve to existing files
inside that crate. Computed include paths and runtime reads were not established
by this scan. This extends the existing top-level fixture ownership check.

`git diff --name-only a0fb23ea HEAD -- crates Cargo.toml Cargo.lock build.rs` is
empty; `git diff --name-only 9a2da9ac HEAD -- crates/turbo-dom-raster` is empty.
These independently support reuse of the recorded native/raster tracked-input
scope. They do not verify ignored generated trees, independently reproduce
coverage percentages, or turn previous platform runs into final-platform proof.

No Chrome capture, native compiler, timing, full matrix, SDK build, publication,
or floor change was performed. Native stream-handler normal/snapshot behavior
was source-reviewed against its isolated slot/cleanup tests and existing receipt;
it was not independently executed here. The npm runtime's documented stream
stubs remain distinct from that native implementation. The full Vitest runner
was not rerun; only its actual adapter setup/teardown entry point was exercised.
