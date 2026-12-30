# #668 redundant owner predicate — ACCEPT

Read-only review. No Cargo, runtime, or source edit. Approve removing only `&& functions(style)` from `fixed_flat3d::owner` (old line106), with a short implication comment. No admission policy is widened.

## Exact implication

`context_style` at fixed_flat3d.rs88–93 requires `(initial_or(transform, [none, initial, unset]) || functions(style))`, in addition to the other unchanged gates. `initial_or` at fixed_containing.rs4049–4055 accepts only an absent transform or a CSS-whitespace-valid trimmed case-insensitive exact allowed keyword.

`uses_depth` at fixed_flat3d.rs8–29 is false when transform is absent. Each of the exact accepted keywords has no opening parenthesis, so `function` at fixed_containing.rs5112–5115 returns None and `uses_depth` returns false. Therefore `uses_depth(style) == true` implies the initial/absent alternative is false. If `context_style(style)` and `uses_depth(style)` both passed, `functions(style)` already passed in `context_style`. The later identical check cannot reject any additional style.

## Stable read and side effects

ComputedStyle.map is `Arc<BTreeMap<String, String>>` (cascade.rs26–27). `get(&self)` at174–175 is exactly `self.map.get(property).map(String::as_str)`: no callback, lazy resolution, interior mutation, or host getter. Mutation uses `&mut self` and Arc::make_mut at209/219. The predicates receive the same shared immutable reference. `functions`, `uses_depth`, `function`, and their grammar checks have no style write; repeated parsing cannot observe a different transform value.

The removed call can allocate temporary argument vectors/lowercase strings, but has no admission side effect. Avoiding that redundant parsing is not a measured performance claim. All owner-box, origin, source/provenance, physical-context and flat-effect gates stay in the same order. No false branch is hidden: the repeated functions(false) outcome after the preceding two true outcomes is logically unreachable in this source.

## Scope

ACCEPT this single conjunction deletion only. This is not whole-#668 acceptance or a claim about general3D, composed world inverses, or unrelated coverage. Existing actual test receipts remain parent-owned.

Reviewed file SHA256 values (before deletion):

- `crates/turbo-dom-layout/src/layout_snapshot/fixed_flat3d.rs`: `43e708e4ba24b6db151b99c4a12ed3eb88432662d3f77e2d60fdc23dc8fa54ac`

- `crates/turbo-dom-layout/src/layout_snapshot/fixed_containing.rs`: `43dafb50abf232ad3cd525655711766b599531c700fe669a1bc01d5cd6af4891`

- `crates/turbo-dom-layout/src/style/cascade.rs`: `0355e7c9a3e7c512131f50227bc7bb9b2200e4a822977da03ee9cc981838170b`
