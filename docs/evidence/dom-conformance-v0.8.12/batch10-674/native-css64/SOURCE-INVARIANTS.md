# Final source/admission guard review

Read-only review of the actual R6 source and `shared-674-unit-r6/runtime/{changed.json,unit.json}`. R6 reports 53 passing units; this review runs no code and grants no coverage exclusion. Receipt/State guards are owned by the other reviewer and are outside these conclusions.

## Concrete reachable residuals — not invariants

| Source coordinates | Real path / exact control | Classification |
| --- | --- | --- |
| `live.rs:506–507` | Capture an actual document with two different composed children, then swap their order in the public composed-children provider before styling. Styling reads the provider again (`live/style.rs:46`). Identity/path lookup in `grid_source_matches` no longer matches. The old large reveal tests reject first at `enqueue_grid_children`; they do not prove this return. | Reachable. Owner is adding a same-budget swap control. |
| `live.rs:492`, second disjunct | Capture a small composed root. Later return more than4096 actual element handles from the same real Tree as document-root children during styling. `style_with_layers` obtains children again from the root provider; `styled.len()` exceeds4096 even though captured identities did not. | Reachable hostile-host composition boundary, not a proof invariant. No need to fake a LiveCapture. |
| `flex_allocation.rs:122` | A real flex item contains a span with author CSS `display:inline-block;width:10px;height:10px`. `build_flow` makes `Lines` with `InlineItem::Atomic`. The `matches!` false arm runs. | Reachable. Raw LLVM has line123=6 hits already; missing122 is the macro false arm, not proof that Lines is unreachable. |
| `flex_allocation.rs:130` | Set the existing empty item0 to `display:flex`. `box_kind_for` constructs a genuine `BoxKind::Flex`; the original source/style guards can pass before `leaf_content` rejects the kind. | Reachable. Owner is adding this case. |
| `flex_witness.rs:107` false | Supply real CSS opacity on the owner and its actual captured SourceId through the public stacking-context snapshot API. `validated_contexts` validates the live identity; `mark_contexts` marks the real style after source comparison. `plain_context` rejects it. | Reachable. Existing helper hardcoded an empty host context list. No direct private-flag setter is needed. |
| `flex_allocation.rs:211` false | Put actual non-whitespace text directly inside the flex container. `boxgen::flex_grid_children → flush_flex_text → anon_lines_box` uses `parent_style.inherited_only()`, which calls `ComputedStyle::from_pairs` and has cascade provenance false. | Reachable. Earlier nested-text case does not create an anonymous direct flex item. |
| `flex_allocation.rs:67–68`, `135` false | A real `display:contents` intermediate element wraps item0. `contents::visit` promotes the actual child box while its live captured source path retains the intervening wrapper. The path length is owner+2, not owner+1. | Reachable. Corrects my earlier provisional direct-path invariant note. No source identity is forged. |
| `flex_allocation.rs:80` count<=64 false | A real flex container has65 ordinary, explicitly sized/min-width:0 items. The full live witness permits up to4096 sources; the allocation Source domain separately caps64. | Reachable. Not implied by the4096 traversal bound. |
| `flex_allocation.rs:102` false | Explicit owner width remains100px but owner padding/margin is a relative unit. `qualified_owner` passes its width check, then `source_lengths` rejects the frame syntax. | Reachable raw-grammar restriction. |
| `flex_allocation.rs:148` finite false | Existing canonical `parse_raw` parses the numeric prefix as f32 without a finite filter; e.g.1e100px can produce `Px(inf)`. `original_length` adds the required finite rejection. | Reachable grammar contract. Owner's grammar-unit work should cover it; do not waive. |
| `flex_allocation.rs:207` final border predicate true | Public ordinary ComputedStyle with a `border-left-width` property enters the final frame-length clause. | Reachable pure grammar contract, no source-capability assertion needed. |
| `flex_allocation.rs:216–218` false | A vertically writing direct flex child, an absolutely positioned item, or a floated item supplies actual box roles/styles; these are rejected separately. The owner-vertical case rejects earlier at native_domain and does not cover child writing_root. | Reachable; no general unreachable claim. |
| `flex_allocation.rs:215` false | A real document root itself is given `display:flex` and explicit width. The root LayoutBox is genuinely marked DocumentRoot. | Reachable owner role restriction, not a source-ID invariant. |

These are finite examples for the reported remaining outcomes, not a request for another broad feature or test campaign. Their actual execution or accepted residual classification belongs in the final receipt. No new test pass is claimed here.

## Proved production-pipeline invariants

1. **`flex_witness.rs:29` cascade-provenance false after a valid token.** The production `Witness::from_verified` call is only in `live::snapshot_with_optional_layers`, after `styled_snapshot_input`, exact pre/post styled-forest equality, and native source stamping. The real cascade constructor sets `cascade_provenance:true` (`style/cascade.rs:1599–1610`). Stamping adds only the private token; `mark_contexts` clones with a context bit and does not erase provenance. Replacing a style through the public post-cascade hook breaks exact equality; `from_pairs` or `inherited_only` also lacks the private token and returns at the preceding token lookup. There is no public token setter. Thus this particular false-provenance/valid-token state cannot be produced by that admitted pipeline. Direct mutation of a private token to reach it would not be a genuine public-input test. This is a pipeline invariant, not a proposal to remove its defensive guard or denominator.

2. **`flex_allocation.rs:71–72`, `88` same-owner or repeated native child ID.** The caller is `layout_flex → build_leaves → enable_native_css_units → Source::from_native`. Native box IDs are allocated freshly by `Ids::alloc` (`boxgen.rs:1120–1123`), and `Ids::sourced` always calls alloc; it records source correspondence but does not reuse an ID. Flex children are freshly built by `flex_grid_children/block_child`. The owner is built separately and cannot equal a child ID. Real repeated composed nodes are rejected by the exact live capture/witness before allocation; generated anonymous boxes also get a fresh alloc. Thus this exact allocator call path cannot yield duplicate native LayoutBox IDs or owner==child. This does not imply the distinct source-path checks are unreachable: display:contents is the counterexample above.

3. **`flex_allocation.rs:80` count!=0 false and ids==count false at this caller.** `layout_flex` returns immediately for empty `items` (`flex.rs:2481–2483`). `build_leaves` maps every input item once, without a filter (`flex.rs:1424–1443`), and `new_with_children` copies exactly that resulting leaf vector. `enable_native_css_units` reads that root's child vector. Counts therefore agree, including positioned items. The separate count<=64 failure is reachable and is not included in this invariant.

4. **`Source::matches_used` owner style/witness and native!=owner checks (`flex_allocation.rs:41`, `48`, owner component only).** Source is constructed only after `witness.matches_style(owner.style)` succeeds. It stores a cloned immutable style and an opaque Arc to a Witness whose map has no mutator. It stores only children that passed unique_child. No method mutates those Source fields afterwards. These specific stored-owner/source-identity comparisons cannot later become false through public input. The supplied used vector's length/order is separate State/tree contract and is not waived by this proof.

## Guards not safely proved invariant here

- `plain_source:212–214` missing token/anonymous/table-grid outcomes after earlier predicates: common anonymous text fails already at211. Full exclusion would need proof over every box transform, table wrapper and generated-role producer. I do not claim that exhaustive proof from the current scan.
- `direct_child_path` prefix and ordering outcomes are protected by exact captured source paths and original box traversal, but flattening already defeats the length part. No blanket waiver of the entire helper is valid.
- Grammar helpers remain legitimate plain ComputedStyle contract tests. Their rejection arms should not be called impossible merely because normal canonical cascade expands some shorthands first.
- Layout tree/cache completion, request finiteness and State outcomes are outside this source-only review.

# Closed final role audit: plain_source212–214

This section supersedes the earlier open classification for these three guards. Scope is the **actual production allocation call path with an installed native Witness**, not arbitrary crate-private predicate calls or hand-built boxes. Defensive checks remain in production and remain in the measured denominator. No exclusion, fake role, or additional test is proposed.

## Exhaustive role creation and copy inventory

`LayoutBox.source_role` and `SourceRole` are private to `layout/boxgen.rs` (field39, enum294). Repository-wide searches found no role assignment outside these constructors/copies:

| Role creation/copy | Exact implementation | Provenance and shape |
| --- | --- | --- |
| AnonymousInlineFlow | `anon_lines_box`, boxgen2318–2346, sole constructor at2325 | Style is exactly `parent_style.inherited_only()` at2327; method cascade193–199 calls `from_pairs`, whose cascade flag is false and source token None at264/272. |
| TableGrid | `table_kind`, boxgen1631–1666, sole constructor at1645 | A captioned table appends this box **inside** the table's children. Kind is `Table(rows)` at1650, displayTable. It returns `Table(captions)` at1666. Style is `grid_style`, which clones the table at1672 and keeps cascade/token; it does NOT clear provenance. |
| Other native source roles | `source_role`, boxgen1837–1854 and `build_block_box`1917 | Ordinary/FormControl/NativeIframe/AudioControls/DocumentRoot only; never AnonymousInlineFlow or TableGrid. Style is the actual element clone at1919. |
| Marker early return | boxgen1866–1890 | Ordinary role; actual element style clone. It cannot create either disputed role. |
| Anonymous ordinary box | `anonymous_box`, boxgen2631–2654 | Ordinary role, accepts its supplied style; cannot create either disputed role. Callers are root/default, backdrop/default, and list-marker inherited styles. |
| Clone | `#[derive(Clone)]` boxgen36 | Copies role, kind and style together. |
| Relabel copy | `relabelled`, boxgen766–816 | Kind is mapped variant-for-variant, preserving Table and nesting. Style is `Relabel::style(self.style)`; writing165 starts from a style clone and only uses property set/remove. The `clone_shallow` fallback is used only here and its default style is always overridden by the explicit relabelled style at792. |
| Shallow copy | boxgen845–868, sole caller804 | Copies role at848, temporary default style at850; does not escape without the explicit replacement above. |

`anon_lines_box` is called only by flex text wrapping2274, ordinary run wrapping2359, and inside-marker wrapping1981. All call the same constructor; there is no second role path. `anonymous_box` cannot relabel a supplied box's role. Non-boxgen matches for LayoutBox are function return types, test helpers, or use `anonymous_box`; private role visibility prevents an external constructor. The only `.kind =` and direct non-constructor LayoutBox `.style =` matches outside these routines are test code; Taffy node style mutations concern a separate taffy::Style, not a native LayoutBox.

##212: missing source token after cascade provenance

Closed invariant for this production path:

1. A native Witness enters Ctx only through `live::snapshot_with_optional_layers`: actual cascade → bounded exact source forest → native source stamping (`live519–535`) → exact pre/post equality → `Witness::from_verified` (`live603–607`). The live cascade creates provenance true at cascade1602, and stamping gives each real element its private source token. A public post-cascade replacement cannot pass exact equality. Context marking clones the style; it does not strip the token.
2. All real element box styles clone those stamped styles (`build_block_box1870/1919`). Property transforms `set/remove`, `inline_fragment_style`, grid_style, and writing::Relabel::style retain the private token and cascade flag. None assigns either field.
3. All newly constructed styles that lack the token also lack cascade provenance: Default derives false/None; `from_pairs` explicitly sets false/None; `inherited_only` delegates to from_pairs. These cover anonymous text, generated alt fallback (boxgen2130), form fallback1806, marker style (list_marker259–263), root2486, and backdrop2614. They short-circuit at211.
4. A repository-wide search finds only three field-initialization families: Default, from_pairs(false/None), and the actual cascade(true/None). The latter is stamped before this live layout path. The sole production token writer is `live::stamp_source_order`. `clear_native_source_order` is `#[cfg(test)]` (cascade52–55); all calls are tests. No production operation clears only the token while keeping cascade true.
5. Independently built/scratch layout policies have no opaque Witness; native_domain/Source's Witness lookup refuse them before a stored Source can be made. Public styled-tree or mutable LayoutBox inputs cannot supply the private Arc Witness to this admission path.

Therefore `has_cascade_provenance()==true && native_source_order()==None` cannot reach212 in the admitted production path. This is not a statement that all freshly cascaded styles in the entire crate have tokens; they do not until the live producer stamps them.

##213: anonymous role after earlier guards

Closed short-circuit invariant. The sole AnonymousInlineFlow constructor always gives the role an inherited_only style with cascade false. Every copy preserves that fact: Clone copies it, Relabel clones then changes only properties, and shallow-copy default also has cascade false. No role setter or production box-style replacement can reattach a different cascade-true style. Hence an AnonymousInlineFlow item always returns false at211, before the anonymous-role guard213. The already added direct-owner-text control exercises this genuine early refusal. The213 defensive guard cannot independently become false in this call path.

##214: table grid role after earlier guards

Closed structural caller invariant, **not** a false-cascade argument:

1. The sole TableGrid constructor is nested under a captioned `BoxKind::Table` and itself has BoxKind::Table, never Flex.
2. Sole production `layout_flex` call is `block::layout_content` at3050, selected only by `BoxKind::Flex(kids)`. Sole `Source::from_native` call is `flex_tree::enable_native_css_units`170, itself called only from `layout_flex`2509 with exactly those immediate Flex children.
3. A grid cannot be the owner: its kind is Table, and copies/relabel preserve kind. It cannot be an immediate Flex child: `flex_grid_children`2245–2259 builds each item from actual StyledNodes through block_child/build_block_box. A captioned table produces a Table wrapper item containing its generated grid; no pass flattens that generated grid into the outer flex item list.
4. `display:contents` does not break this proof. `contents::visit` flattens the **StyledNode** tree before generated table grids exist. A contents table skips table_kind altogether; a rendered table keeps its Table wrapper.
5. Table handling explicitly consumes grids through `table::grid_of/grid_items`1704–1714, not a Flex dispatch. Native grid style clears host top-layer metadata at1676. Independently of that flag, even top-layer hoisting cannot make a grid a Flex child: the sole hoist caller is build_root2489, whose build_flow root is always Lines or Block; hoist_top_layer2543–2549 only appends an Atomic to root Lines or a child to root Block. The lifted box keeps its Table kind. Thus this argument does not depend on assuming that author CSS can never contain an internal-looking property. Normal copies preserve kind/nesting and no production kind reassignment converts a TableGrid to Flex.

Thus an actual table grid may possess cascade/token, and `plain_source` could legitimately reject such a box in an isolated predicate contract test. But it cannot be passed as owner or immediate item to the current native allocation caller with its Witness; the214 false outcome is structurally unreachable in that production path. This proof does not waive ordinary table wrappers or the reachable display:contents source-path refusal.

## Result

The three specific post-cascade guards212–214 now have closed, different proofs: preserved-token invariant, earlier cascade short-circuit, and caller/box-shape exclusion respectively. No source or role flag was changed. Raw measured coverage must still be reported as measured; these statements explain residual defensive outcomes rather than relabel them as executed tests.
