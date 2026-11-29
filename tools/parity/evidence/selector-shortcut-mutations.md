# Selector shortcut mutation controls

Validated on the release source at `52c08aa1cd16d43bc599c39ee8d72992c64f748f`
with the recorded macOS ARM64 V8 15.8.62.31 SDK. Logs remain under
`.worktrees/v088-selector-shortcuts/.evidence/selector-shortcuts/`.

The focused `selector_shortcut_escaped_stateful_and_collection_conversion_contracts`
test checks escaped class, id and attribute selectors combined with `:required`,
matching document querySelector/querySelectorAll and Element.matches results.
It also checks querySelectorAll object-conversion diagnostics. Its work counter
requires primitive selector arguments to bypass the object-conversion helper,
and an object passed to matches positively verifies that the helper is exercised.
This extends the existing SELECTOR_WORK accounting; it does not expose a guest API.

- Original implementation: one test passed (`green-counter.log`, SHA256
  `cbbc8f61e3f8842c1256528d484f09ade0beac5cca21b6076841da1b505cdc94`).
- Exact 4211 `guest_conversion && matches!` to `||` mutation: failed the helper
  work budget (`mutant-4211-counter.log`, SHA256
  `1b5a63d20857bf8ae7e48afe244bf9c63ad2cc88aacf2eba86080d02912478bf`).
- Source restored byte-for-byte: one test passed (`restored.log`, SHA256
  `e76d7cab3eb714ddc25a8ab550fe7ab04557b1e6eee428754b45cf3805bd0dd5`).
- Exact 4260 `transformed == *scalar` to `!=` mutation: existing
  `popover_selector_state_uses_private_live_native_structure_without_dom_mutation`
  failed its selector composition assertion (`mutant-4260.log`, SHA256
  `4733b8d0fb122e0c5bf73807d6ebffd4a48455c6da51a16712600575cb25a47e`).
  Restored test passed (`popover-restored-2.log`, SHA256
  `d9c696c3426b56d140bf72cf1441048471ae07e5a44d9dc64977b1ed408a5ab8`).

## Rewritten valid-scalar unit-path candidate (4264)

The 4264 `String::from_utf16(&units).is_err() || units.contains(&92)` to `&&`
candidate survives the behavior test (`mutant-4264.log`, SHA256
`a14530e38554fd65d7d9bc1811e54ef7204d0c28e47016aa2a8da7036fec8e29`).
It changes a parser dispatch shortcut. The following observations explain why
the focused cases survive, but do not establish complete equivalence:

1. `selector_argument` reaches this expression only after it has a rewritten Rust
   `String`. `units` is collected from `transformed.encode_utf16()`, which is always
   well-formed UTF-16. The original flag therefore equals the backslash check;
   the mutated flag is always false. The earlier original-units branch is untouched
   and continues to preserve lone-surrogate inputs.
2. The scalar parser `Tree::parse_selector_cached` (`rtdom/query.rs`, function at
   line 2257 on the audited source) normalizes DOM selector text and sends strings
   containing a backslash through `units::list` after UTF-16 encoding. The unit
   parser `dom_list` (`rtdom/query_utf16.rs:687`) normalizes the same well-formed
   text and calls that same parser. `selector_source::normalize_str` normalizes
   characters; the unit path normalizes their UTF-16 encoding. There are no lone
   surrogates in this rewritten branch to distinguish these representations.
3. All six consumers retain equivalent matcher scopes: Element.matches uses
   `matches_scoped(node, ..., node)` / `matches_units_scoped(node, ..., node)`;
   closest supplies the original subject as scope in both paths. Element/fragment
   queries exclude their receiver and keep descendant order; NodeRef's scalar
   route uses scoped descendant matching or document candidates followed by its
   descendant filter. Document queries use the same complex selector predicates
   in document order. See `node_ref.rs:189,208`, `query.rs:42,2284,2310` and
   `query_utf16.rs:699,730,734` in the audited source.

The routes differ in caching, indexing and traversal. Independent review requires
stronger evidence before calling them equivalent across all states. Added detached
element and DocumentFragment `:scope` plus escaped-class `:required` controls also
pass on both original and mutated implementations (`scope-green.log` and
`scope-mutant-4264.log`). The 4264 candidate remains unresolved and is not counted
as caught. No production code was removed or rewritten to hide it.
