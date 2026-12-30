# #674 kernel defensive-arm invariant review

Finite read-only review of R4 INVARIANTS.md and frozen R5 `kernel-pipeline-candidate-r5-final/source/src/compute/flexbox/css_units.rs`, SHA `eba6dfb5ca1d1217d95bfad784a019d509da6af03f993b642c408955029e7c48`. Reviewed its real upstream flex call path and safe public Style views. No code change, Cargo, runtime, browser or fabricated Item control was performed here.

**Five residual arms and the two no-progress/fallthrough return lines have source-backed unreachable proofs on the admitted real pipeline.** Parent may classify only those exact defensive outcomes under the user's comment-skip rule, while preserving raw coverage and uncovered counts. This does not turn them into executed coverage. Base/hypothetical negative predicates were not proved unreachable and properly received direct scalar unit checks instead.

## Exact reviewed outcomes

| R5 source coordinate / path | Classification |
| --- | --- |
| css_units.rs178, `!constants.is_column` false after `constants.is_row` true | Unreachable from compute_constants |
| css_units.rs187, `inner == actual` false after both unit conversions succeed | Unreachable at the hook's admitted row stage |
| css_units.rs317, `border_box > MAX_UNITS` true | Unreachable after admitted input budget and allocator; negative border remains a real refusal |
| css_units.rs81, allocate(...).is_none true after input_budget succeeded | Unreachable through the only two None exits proved below |
| css_units.rs445, `!freeze_violations` true; return None446 | Unreachable after nonzero active integer violation sum |
| css_units.rs451, final None after inclusive bounded loop | Unreachable after strict active-count decrease; retain raw line gap |

The first table describes five residual source-arm outcomes, with the final fallthrough return an uncovered line/control consequence. Do not invent extra counted arms from unmapped returns or count comments as executions. Map to the exact final LLVM source coordinates if later comments move them.

## Copied-axis proof, including changing public Style views

`flexbox.rs427-435` reads one `dir = style.flex_direction()`, then derives both flags from that same Copy enum value. `style/flex.rs156-163` uses disjoint Row/RowReverse and Column/ColumnReverse matches. No later code assigns those flags. A legal Cell-selected getter can return another direction later, making the final `constants.dir == style.flex_direction()` fail; it cannot make the already copied flags simultaneously row and column. No immutable-style assumption is needed for this proof.

## Paired-main-size proof

Before the hook, `flexbox.rs274-281` either reads `node_inner_size.main(dir)` and assigns that identical scalar to `inner_container_size.main(dir)`, or calls determine_container_main_size and copies its result back into node_inner_size. The called function also pairs those assignments from one local inner_main_size (`flexbox.rs1163-1166`). No intervening assignment separates the two fields before resolve_requested at300. Percentage-gap resolution can change only gap.

same_axis has already required the copied dir to be row before resolved_container. Thus both width fields are the paired main scalar. units rejects None/nonfinite/out-of-grid/out-of-range independently. If both conversions succeed, their resulting integers are equal, including ±0. Subsequent public Style getters cannot mutate these private copied AlgoConstants fields. Negative inner and gap outcomes remain real and must stay tested.

## Finite arithmetic and progress proof

Only the admitted pipeline is covered: try_resolve checks1..64 items; item_inputs establishes finite nonnegative grow/shrink from actual f32 fields; scalar unit fields are bounded; and input_budget succeeds before allocate. The allocator then reads/writes local Items only, with no trait calls or public getter callbacks. Safe changing Style views therefore cannot modify its inputs mid-loop.

No sum/sign proof relies on overflowing arithmetic. With `M=2^24-1`, input_budget charges nonnegative absolute values for base, hypothetical, min, max, frame and margins. Each admitted initial magnitude is <=M. A distributed extra is obtained by saturation to i32; every subsequent target is <=M+2^31 (or an already bounded min/hypothetical). With at most64 items, free-space, candidate/violation and all integer sums remain far below2^39, hence far below signed i64 overflow. Before budget admission, unit conversions and the at-most64 four-edge/other bounded fields also keep the budget's own accumulation far below i64 limits. No i64MIN abs occurs.

Grow weights are finite f32-derived values. Shrink weights multiply them by base/64 with base<=M; at most64 such weights remain many orders below f64 overflow. Prefix weights are finite/nonnegative; zero prefix chooses fraction0 and otherwise fraction is in[0,1]. distribute overwrites each active item's violation and returns exactly the sum of those active integer violations. A nonzero integer sum has at least one summand of that sign. freeze_violations visits the same active set and freezes every like-signed violation; at least one item freezes. Frozen is never cleared inside the loop.

Starting from at most N active items, every non-returning pass reduces that count by at least1. `0..=items.len()` allows N distributing passes plus the final all-frozen check. Thus neither the no-progress None nor the final None can be reached from admitted inputs. Consequently allocate(...).is_none cannot be true on that call path. This is not a claim about arbitrary private Item values in a unit function or unsafe caller mutation.

## Individual upper-border proof

Initial frozen target is hypothetical. Its target+frame is <=hypothetical+abs(frame)<=input budget<=M. For shrink distribution, signed rounded/saturated extra is nonpositive, so candidate<=base; min/zero clamping gives border at most max(base,minimum,0)+abs(frame)<=input budget.

For grow distribution, positive remaining is distributed in reverse with fractions in[0,1]. Each rounded/saturated extra lies in[0,remaining]; subtracting it preserves that interval for following items. limited_space either keeps current free space or uses a smaller positive fraction of initial free space. A still-active item's nonnegative base is debited in both current and initial free-space formulas. Frozen targets/hypothetical values, other bases and gap are nonnegative. Hence for either positive source free space F:

`base_i + extra_i + frame_i <= inner + sum_{j!=i}(abs(frame_j)) + sum_j(margin_budget_j)`.

The item's own base/frame debit cancels its border candidate; omitted debits can only increase the RHS. That RHS is <=the checked input budget<=M. A max clamp cannot increase candidate. A min or zero clamp instead bounds the border by minimum+abs(frame) or abs(frame), also charged to input budget. This proves only individual border_box>MAX, not the later aggregate-output budget check.

## Important real guard that must NOT be skipped

`output_budget`'s final `budget <= MAX_UNITS` can fail for legal negative margins and is not redundant. Example in CSS1/64 units: one child, inner4,000,000; base=hypothetical=minimum=frame0; grow1; margin_left=-8,000,000, margin_right0, no max. Input budget is12,000,000<=M. Allocation yields target12,000,000<=M, but output budget target+abs(margin)=20,000,000>M and must refuse. This is representable with real fixed public Style values (inner62500px, basis/min0, left margin-125000px), not a private corrupted Item. Preserve that aggregate guard and its genuine test.

## Coverage and remaining acceptance

R4 raw354/356 lines and129/136 source arms remain historical exact results. R5's added scalar-negative predicate test may cover the two base/hypothetical arms; only its actual export may establish that. Do not report a missing branch as hit, remove an exception from raw totals, raise a floor or turn scalar helper coverage into browser/native-adapter acceptance. Any user-authorized exclusion must quote these exact admitted-pipeline proofs and preserve original raw lines/arms alongside adjusted scope.

This review supports finite defensive classification only. Final source/package regeneration, exact archive/consumer proof, native join and actual final coverage remain parent's coordinated gates.
