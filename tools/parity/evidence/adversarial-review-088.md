# v0.8.8 adversarial review and integrated validation

This records two review rounds against release changes since `73d8d777`.
Round 1 used four completed personas (a failed initial guest lane was replaced
by a fresh lifecycle reviewer). Round 2 used four fresh reviewers: lifecycle and
reentry, npm browser conformance, native/CSS performance, and raster/platform.
Each confirmed finding was read and executed; fixes retain causal RED/GREEN
controls and relevant inverses. This is bounded evidence, not universal safety.

## Integrated fixes

- Frozen relative document bases (#593) now preserve history-independent state
  and refresh at the Chrome-observed light/shadow structural and attribute
  boundaries. Empty fallback behavior, adoption, reset, invalid form URLs and
  auxiliary-document provenance have independent controls. See the
  [native receipt](issue593-native-frozen-base.md) and tracked npm fixtures.
- Label activation/association excludes non-labelable and hidden targets, obeys
  first-ID blocking, explicit empty `for`, detached roots and shadow boundaries,
  and returns labels in tree order. Private classifications, captured operations
  and null-prototype descriptors avoid the reproduced guest callbacks. Original
  controls remain immutable; see [npm evidence](npm-label-association-round2.json).
- `document.open()` retires Document-specific IDL handlers as well as native
  listeners, so reassignment attaches a fresh listener. Foreign-document handlers
  remain active. Cleanup and readiness construction avoid reproduced inherited
  getter callbacks. The original local `adversarial-stream-document-handlers-own-slot-088.json`
  receipt is not retained in this checkout.
- Native CSS installation no longer walks each node's complete ancestry
  independently. A 1,024-node chain falls from 524,800 to 1,024 parent reads;
  125 exhaustive small graphs preserve first-error ordering. Fresh-addon tests
  retain owner/token, failed-replacement, disposal and limit checks. See the
  [cost receipt](css-assembly-validation-cost-088.md).
- CSS shadow capture reuses a validated host relationship; raster metadata uses
  canonical inherited percentage font sizes, and owned scenes move decoded RGBA
  storage instead of copying it. These are deterministic work/allocation and
  pixel-equality controls, not end-to-end speed measurements.

Returned patches were also checked before acceptance. That caught inherited
handler-slot and label descriptor getters plus repeated label-root searches.
The final label implementation uses 172 backing-child reads for the recorded
80-label/86-node case, versus 13,772 in the initial association fix. The 6,000-node
walk passes; its baseline also passed, so no reproduced stack-overflow claim is
made. The raster/platform round-2 reviewer found no new defect, executed 122
Python checks and reproduced both canonical generated sources; that lane did not
independently rerun native/pixel/Windows tests.

## Source-scoped gates

Final code is `8332662b3b73c9468b2a1cf58062f85f9349f983` before these notes.
Native normal/snapshot and coverage ran on `a0fb23ea`; all 2,042 checked native
inputs remain byte-identical after the npm-only follow-ups. No edits occurred
under the active native tests. The final npm run used the newly built N-API addon
whose hash is recorded in the JSON receipt.

| Gate | Result |
| --- | --- |
| npm runtime | 1,365 passed; 100% lines/functions, 97.41% branches (97.3 floor) |
| Vitest / Jest | 32 / 3 passed |
| Native browser environment, normal | 1,307 passed, 6 existing ignored |
| Native browser environment, snapshot | 1,307 passed, 6 existing ignored |
| Browser-environment coverage | 26,885/27,545, above unchanged 97.6% floor |
| Core coverage | 14,586/14,586, unchanged 100% floor; final core inputs unchanged |
| Local raster package | 589 passed |
| Parser/CSS native reviewer | 165 Rust tests, 16 fresh-addon tests, 30 wire tests |
| Strict Clippy, formatting, complexity | Passed; unchanged CC9; generated dependencies not reformatted |

[Raster CI 46676687561](https://github.com/miaskiewicz/turbo-dom/actions/runs/46676687561)
passed strict feature checks, full feature tests and all unchanged 100% floors:
default 5204/5204, avif 5344/5344, jxl 5230/5230.
Each report matched all 38 recorded current raster source files. Its raster
inputs are unchanged by the later browser-env/npm fixes. Earlier Windows/Linux
V8 package CI retains its original source scope; these notes do not relabel it
as a current full-platform run.

## Remaining release boundaries

No PR, tag or publication is created. Manifests remain 0.8.7 until release prep;
v0.8.8 is the development target. Full prerelease mutation/platform checks and
portable SDK/publisher gates remain separate. JavaScript remains the npm CSS
default; these work-count improvements do not establish Rust/JS speed parity.
