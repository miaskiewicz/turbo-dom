# Pinned xml-entities controls

The manifest pins unmodified upstream WPT sources at `e4262470e942d456c363f674c6b5eec749845aca`.
Original source bytes and the WPT harness are saved in
`docs/evidence/dom-conformance-v0.8.12/batch7/wpt-source-inputs.json.gz`.
Upstream licenses: https://github.com/web-platform-tests/wpt/blob/e4262470e942d456c363f674c6b5eec749845aca/LICENSE.md

Run `node harness/dom-wpt/selection-range-run.mjs --suite xml-entities --wpt PATH
--engine npm --parser native --mode spec --out FRESH.json`. Repeat with
`--parser wasm` and `--mode chrome`. Rust uses `--engine browserEnv
--probe PATH_TO_PARITY_PROBE`; pinned Chrome uses `--engine chrome
--mode chrome --chrome PATH --playwright PATH`. Pass flags on one shell line.

The manifest fixes exact test names, source hashes and counts. Assertion failure
proofs are checked, not discarded silently. Reports retain mode and actual
parser/adapter identity. These cases are not counted as new DOM-only variants
for the separate 200-case expansion.
