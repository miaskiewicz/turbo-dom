# Issue 668: finite current-work handoff

User narrowed work: finish the current repair and validated batch, then merge and hand off remaining work. No new feature expansion, general renderer rewrite, SDK update, publication or remote CI is authorized here.

## Current coherent proofs

Parent R24 imported accepted release `be458d443e99bf8ddeb614e7b6b6289efe1c6ab7` private target-query helper into the transform candidate. The original flat `rotateZ(0deg)` owner with one fixed `translateZ(100px)` child matched the original Chrome 158 input: exact BCR and all 201 complete hit stacks. Cases 0/1/3 of the old four-case fixture still explicitly reject unsupported preserve-depth contexts. R25 changed only case 2's old expectation after this actual proof.

Parent R26 executed all 183 selected actual Rust units successfully: accepted hit/target 123, prior transform/paint catalog, two genuine raw-matrix math inputs, the complete case-2 comparator, eight existing related units, and four real public-input gap units, deduplicated. Actual R26 source manifest has 110 entries. No new unit coverage result was claimed from that plain functional run.

Parent R28 added the 20-scene public diagnostic and actual Chrome fixture. Its actual manifest has 111 entries; extra Cargo guards are separate. All 20 native rows were emitted before the final assertion. There were 18 admitted snapshots and two exact unsupported captures. Six admitted rows failed. Raw fixture, immutable native binary, source map and failures remain preserved.

- Static-owner rows 2/3/4: owner BCR matches, absolute child wrongly uses viewport containing block.
- Large-hit rows 12/15/16: exact BCRs match; native returns false-positive hits. Row 12 is ordinary stock 2D; rows 15/16 share the same huge projected owner scale.
- Cancellation rows 17/18 are explicit unsupported captures. They are NOT admitted 201-hit matches.

## Ready current repair

`phase2-freeze-r29-static-abs-cb/READY.json` freezes the minimal repair. Production `layout/block.rs` SHA:

`f36102ce944b6b81490cea62bb67e58b6528ecf99f56debd2f51442ea9005476`

Only `expose_positioned_child_block` changes its gate from `contains_positioned(bs) || containment_owner` to `contains_positioned(bs) || own_fixed_cb.is_some()`. The actual frame already comes from the existing certified transform/containment predicate. Legacy positioned/transform owners remain true; supported containment already requires `Some`; the newly admitted case is a certified flat-3D owner whose legacy `BoxStyle` has no transform. Frame calculation, generic 2D grammar/math and public structs stay unchanged.

The appended genuine public unit requires all 12 static/relative absolute-child scenes to capture and match both BCRs plus all 201 complete hit stacks. Existing full-20 strict diagnostic remains unchanged. Rust CC9 passed. This freeze has not been built by this worker. Parent owns the next native lease and import.

## Finite new-flat-3D hit capability proposal

Implemented and frozen for Parent review in `phase2-freeze-r30-hit-domain/`; not yet compiled. R31 adds only a genuine zero-width-body test inside the existing boundary unit, with no production or test-name change. The implementation derives a private per-snapshot hit capability from actual captured native-world box bounds fitting the signed 26.6 `LayoutUnit` offsets and positive extents used by the pinned Chromium and accepted target-query path. Compute it only for new certified flat-3D snapshots, once at capture. Retain geometry. Refuse unproved hit capability with an explicit error, never a guessed false hit. Generic 2D helper and public point `contains` remain unchanged.

This is a declared representation domain, not an arbitrary scale cutoff or a claimed Chromium cull fix. Genuine boundary tests use translated 20px boxes: x=33554400 fits, x=33554416 exceeds signed 26.6 upper offset/extent range once its width is included. Test real construction and public query errors; never forge flags or geometry maps. Negative-bound, ceil-only and extent-overflow constructions are included. Invalid/outside-viewport checks keep their old empty result.

If no such bounded policy is approved and proved, admitted false hits in new flat-3D rows 15/16 remain a merge blocker. Do not merge them as correct. Ordinary 2D row 12 remains a separate old-path failure regardless of the new capability policy.

## Huge old-path gap: preserved, not repaired

Actual Chrome 158 raw output is in `r27-absolute-world-chrome-capture1/`. Original PNGs 12/13/14/15/16 are fully white; stock 2D scale(1e20) row 19 paints blue but has no target hits. This nonmonotone result disproves guessing a simple raw-world determinant or numeric threshold from BCR alone.

Pinned source trace confirms layer background clips are checked before inverse hit mapping; `HitTestingTransformState` maps the query through actual accumulated transforms and produces `PhysicalRect::EnclosingRect` bounds. The latter uses signed 26.6 offset/extent storage. Exact huge-scale culling/paint cause remains unproved. No accepted helper change is proposed. Additional broad source research must not block the finite repair.

Fetched exact source URLs, bytes and SHA receipts are retained in `r29-large-hit-source/FETCH.json`. Earlier pinned inverse/query source is retained in the target-query worker evidence. The strict 20-case diagnostic stays executable through Parent R28's immutable binary and exact filter:

`cssom_view::flat3d_tests::affine_flat_3d_absolute_owner_and_world_inverse_admission_match_chrome158`

Keep its source, fixture, raw failure, profiles and command. Do not relabel this strict failure as PASS or silently remove its old-2D row. The strict default-failing research unit is moved to the public-API example `flat3d_absolute_world_strict`. It retains the full original fixture, all20 raw row comparisons and zero-mismatch assertion, so old2D failures still produce nonzero exit. No ignore/XFAIL/floor waiver was added. The archived R28 unit/source/binary remains intact as well.

## Coverage and final gates

Latest measured coverage is diagnostic R19 only: 45 passing units and two known case-26 failures, 882/905 mapped production unit lines and 311/338 mapped source arms. Failed, smoke and inventory profiles were excluded. It is not complete acceptance coverage. Those old failures were later functionally resolved by accepted target-query integration; old failed profiles are never reused.

Final coverage needs fresh coherent objects/profiles after current repair and any reviewed hit capability. Instrument BOTH owned `layout --test` and `raster --test` units with Rust 1.98 / LLVM22 source branch coverage only. Preserve full bodies of all new/extracted functions, changed lines in old functions, explicit test-item ranges, all unmapped records and raw branch IDs/spans. The R15 reused-body omission in `ensure_paint_available` was corrected. No first-cfg cut, IR proxy, MC/DC claim, forged state or threshold reduction.

Functional regression catalog names are in `r25-unit-catalog/CATALOG.json`; Parent R26 adds four real public-input units for 183. Add the genuine static-CB and precision-domain units explicitly, and keep the strict full-20 failure separate and visible. Do not run broad whole-crate suites automatically.

## Remaining issue scope

Existing validated vertical increment and original WPT bytes remain separate. New flat-3D math retains raw full 4x4 matrices until a proved flat boundary, XYZ origins, used CSS NUMBER/primitive types, positive W and source-backed raw inverse criteria. Source freshness includes COW style, parent, actual tag and effective zoom. Default 2D behavior was deliberately preserved.

General perspective, preserve-3D depth ordering, hidden-backface contexts, unrestricted orthogonal/glyph behavior and original 3D group painting remain unsupported or unproved. OptionA explicitly rejects unproved new 3D paint; no general paint parity is claimed. Original matrix3d WPT Chrome controls exist, but final strict/native/npm profile receipts must remain source-specific and honest. CSS controls give zero credit toward the later 200-DOM expansion.

Actual Surf acceptance for this final coherent transform candidate still requires isolated, hash-labelled real candidate artifacts and consumer proof. Earlier issue-693 Surf proof is separate and cannot be relabelled as issue-668 acceptance. Parent owns immutable package/build handoff, integration, remote push and issue closure decisions.

## Work ownership

Use only this worker's own checkout/evidence for drafts. Shared validation source/target is Parent-owned; no import, Git switch or Cargo without a fresh handoff. Preserve all accepted hit/clip modules and the four disjoint real gap units. Protected private sidecar is untouched. No new agents, features, cleanup, publication or SDK changes were made.

## Latest frozen implementation

R30 supplies a narrow patch for existing block/snapshot/hit production code, a public strict diagnostic example, the static12 unit and two actual boundary/capability units. R31 supplies only the complementary zero-width-body control. Apply production PATCHES to the Parent-selected coherent source, never overwrite a stale full snapshot template and erase the accepted peer/674 registrations. Current default selected count is183+3=186; the strict20 research diagnostic is separate and expected nonzero. Fresh Parent compile/functional/unit-coverage evidence is still required.

## Canonical packaging

See `docs/evidence/dom-conformance-v0.8.12/issue668-final/ALL-NEW-TESTS.json` and `UNIT-CATALOG.json`. All new default tests are mapped to the exact186-unit combined catalog; only the additional3 static/domain units lack final runtime proof. New unadopted paint/WPT replays are explicit strict examples; exact originals and old/new hashes/commands are in `issue668-research-probes/PROBES.json`. Existing baseline screenshot tests are byte-identical to base70a. There are no new ignored tests or active WPT XFAIL assumptions; no WPT pass credit claimed.

Merge this increment normally onto Root release plus674. Do not copy stale full block/snapshot files over newer fields or peer registrations. Deduplicate module registrations and preserve actual accepted helper frombe458. Rebuild and validate186 exactunits, strict diagnostic expectednonzero, scoped lint and fresh UNIT-only coverage. Whole668 remainsOPEN if host/broadgeometry/paint acceptance remains unproved.
