# Vertical fixed boxes and sideways box coordinates

This is a tested bounded increment for #668. It does not complete #668 or #674.
No V8 fork, SDK or consumer dependency changes are made.
The source merge `4a0bf6e8f21d5db30b832b7045a70820a88b5008` is pushed and
remote-verified on `codex/release-0.8.12`. #668/#674 stay open.

The live capture path now admits definite, zero-edge ordinary HTML absolute
owners in vertical-rl/lr, with direct empty fixed leaves and one unambiguous
finite inset on each axis. Resolved logical insets and both directions are
covered. Complete source/style capture witnesses remain required. Replaced
controls, native forced breaks, scrollbars, nonzero edges, nested formatting
content, individual transforms and projective contexts remain outside this
first certificate. Failure remains explicit. The host must invalidate the
snapshot and collected styles together when the live presentation changes;
comparing two old values cannot prove current freshness.

The private writing-mode representation now distinguishes sideways-lr from
vertical-lr. Its reversed inline axis is used consistently for side/rectangle
maps, logical corners and native control point coordinates. This establishes
box geometry, not complete sideways glyph orientation parity.

## Independent controls and review

The new geometry/hit oracle has 240 cases on pinned Chrome 158.0.8127.88.
It varies block/inline blockification, vertical direction, physical/logical and
percentage insets, translation, scale, rotation and mixed affine transforms.
It also checks an unrelated document element. The actual live capture entry
point supplies complete source/style evidence; no guest geometry shim is used.

Three original, unmodified WPT reftests and references are pinned at revision
`e4262470e942d456c363f674c6b5eec749845aca`:
`css/css-writing-modes/abs-pos-border-offset-{001,002,003}.html`.
Their source hashes and complete Chrome screenshots are retained under the
raster fixture directory. Each comparison covers all 960,000 pixels at
800x1200, DPR1. No font substitutions, masks, crops or tolerance are used.

The original -002 test exposed a real error: native source AND reference
were wrong by 24,900 pixels against Chrome, although they matched each other.
A same-engine-only reftest would have missed it. The reversed inline-axis fix
makes all six original source/reference images match Chrome completely.

The same original markup runs through Rust browser-env in strict and Chrome
modes. Genuine npm native/WASM parser paths each run strict and Chrome modes
in fresh owned processes. All 12 npm pairs, 24 actual DOM snapshots, match the
full independent Chrome reference after native static paint. Forced red-box
changes must fail for every pair. No npm live CSS geometry claim is made.
The initial negative checker assumed all inputs contained `lightblue`; its
failure is retained, and the final control changes the actual test boxes.

Review also found that `<br>` was admitted although native box generation
always emits a forced break. A real parsed HTML regression first failed;
the new guard now rejects it explicitly. A second review found detailed proof
scanning before the writing-mode check on ordinary horizontal pages. Cheap
mode/position checks now run first. No measured latency claim is made.

## Actual unit coverage and checks

Final changed production coverage is 179/179 executable unit lines and
108/108 mapped source branch outcomes. There are no production exclusions,
skip markers or lower floors. The 142 unique selected layout tests pass
(148 executions across overlapping focused filters). They include current
stale-style/source rejection, logical corners in every direction, exact work
limits, real native forced-break refusal, and preservation of nearby writing,
form, scroll and fixed-capture behavior. Historical regression controls retain
their original Chrome version labels.

LLVM22 source branch instrumentation is used on the layout unit binary only.
MC/DC is not measured. Exhaustive enum match patterns are not a separate mapped
LLVM branch category; explicit mode/direction/round-trip tests supplement them.
Complete visits have source IDs, and the 4,096-node/32,768-unit bounds prove
that the defensive `usize` overflow case is unreachable here. Impossible
private states are not fabricated to inflate coverage. Exact source hashes,
raw line/branch maps, selected test results and the collector script are saved.

Strict layout/raster all-target Clippy and browser-env library Clippy pass.
Formatting, CC9, JS checks and whitespace checks pass. The normal commit hook
passes: 2,816 tests, zero failures, seven existing optional skips and two
existing TODOs; runtime line/function coverage 100%, branch coverage 97.53%.
Feature commit: `8106cfac76d41da6abb173015beabb4d1b5b465f`.

The browser-env original static-capture test predates the final certificate-only
`br` refusal and cheap-first predicate reorder. Its DOM serialization code and
static box/side mappings are unchanged. This reuse does not establish a final
whole-issue host capture pass. Actual Surf acceptance of the newly admitted
live vertical profile is still pending.

## Reproduction

Run the focused Rust filters `vertical_`, `sideways_lr`,
`layout::writing::tests`, and the raster filter
`vertical_position_original_wpt`. Native browser-env uses
`vertical_position_original_wpt_both_native_modes` with
`host-internals,test-support` enabled.

After building the raster unit target, run the reusable npm bridge with that
exact test executable and its actual SHA-256:

```sh
npm run conformance:vertical-position -- \
  --raster-tests /absolute/path/to/turbo_dom_raster-UNIT_HASH \
  --raster-sha256 ACTUAL_EXECUTABLE_SHA256 --out /fresh/output/path
```

The npm runner explicitly executes the ignored snapshot-consumer unit. It is
ignored in an ordinary Rust-only run because genuine npm adapter assets and
snapshots are required; absence of those inputs is never reported as a pass.

These are CSS reftests. They give zero credit toward the later task to add
200+ distinct additional DOM WPT variants. General vertical/orthogonal,
3D/perspective, mixed-transform and flex/grid acceptance remains open.
