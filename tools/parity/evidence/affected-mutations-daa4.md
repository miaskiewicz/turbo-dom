# Affected-line mutation evidence for daa4

This is a bounded changed-line inventory, not the full 25-shard sweep. The saved
inventory contains 140 distinct mutations against
`daa4c4a1fde83ca482c7d89e2cd25261019746c4`: 139 in `browser_env.rs`, one in
`event_handlers.rs`. The source diff and inventory are retained in
`.evidence/chrome158/mutation-daa4c4a1/`; the inventory SHA256 is
`5d8e26c93d30a9088db625e59f5cd65c71feedf92576348f88c112134b27ccc7`.
The raw-outcome aggregation is `aggregate-attempt1.json` in that directory.
It retains each primary result and replay; it does not overwrite prior misses.

On the original default-feature graph, after the accessor and selector replays,
the exact 140 names have 89 caught, 21 missed and 30 compiler-unviable results.
The separate compiler-log audit found 30 actual compilation errors. The 21
misses are not relabelled in the original aggregate. The following later
observations use changed tests or a different feature graph:

- Three `fast_has_attribute` misses were caught by the boundary and Latin-1
  tests added in `fe4cd985` (origin test commit `b9aedd8e`). Baseline, mutant and
  restored logs are retained in the `v088-mutation-fix` worktree under
  `.evidence/fast-attribute-regression/`. The two capacity mutants abort; the
  namespace flip fails the result assertion.
- The selector-owner roundtrip test, origin commit `1ae3589a`, catches the
  `current_id == id && current_node == node` mutation. The original and
  restored controls pass; mutant fails because the rewrite hook runs once
  instead of twice. Logs are in `v088-mutation-fix/.evidence/selector-survivors/`:
  `owner-baseline-1.log` SHA256 `4eb49d9a7b82ba7ed8ae23c039a45a5756f38328676fc389e95db430df041caa`,
  `owner-mutant-1.log` `bc3de85ea6d8c1edfc1080664fb1d7f034d36a970713208c31a6ddd12ebcdc22`,
  `owner-restored-1.log` `754e615cce70889dd66f43451e9f88bb65f70c6277c5679237397152ea462de8`.
- A real nested host cancellation distinguishes the V8 termination predicates
  at the fast callback's post-flush check. Commit
  `b5e394c9c9ab8e1d3b5d3cccaca640168cb6544e` adds the test; its separate
  `v088-termination-regression/.evidence/termination-regression/receipt.json`
  records baseline and restored green, the OR-to-AND mutant red, and the
  observed `(caught, active) = (true, false)`. That is a changed-tree test,
  not a retroactive original-graph result.
- Thirteen original misses affect test-only profiling helpers excluded from the
  default feature set. The identical 13 names were separately run with
  `fast-api-profile`: 10 caught and one compiler-unviable in the first run;
  the two remaining misses were caught after test commit `a323b108`. The
  unviable replacement requires `Instant: Default`, which Rust rejects with
  E0277. Logs and raw per-mutant outcomes are retained under
  `v088-mutation-fix/.evidence/selector-survivors/profile-mutants/` and
  `profile-two/`. This does not change the default feature graph's outcomes.

The remaining selector controls were committed as
`993ff3b5bdf046ae948ecdf35e0c5ce07bbed897`. Their detailed source, logs,
hashes and graph are recorded in the separate
`v088-selector-shortcuts/tools/parity/evidence/selector-shortcut-mutations.md`
(SHA256 `b5645104c498c46c6703a18eca166c8b0105f6aca7911b510bb784b3ed6dedcf`).
The 4211 mutation was caught by a helper-entry work budget with a positive
object-conversion control. The 4260 mutation was caught by the existing
popover selector composition test, with restored-source green.

The 4264 mutation **survived**, and was not killed. Its rewritten units come
from `String::encode_utf16`, so the invalid-UTF-16 term is false. A subsequent
independent source review supports classifying it as equivalent *conditional on*
the selector APIs' normalization, ordered matching, scoped traversal, cache and
index invariants. Actual connected/detached element, fragment, scope, list and
cache controls support that assessment; they do not prove equivalence for all
states. The selector agent's committed note conservatively leaves it unresolved
because the traversal and cache routes differ. Preserve that distinction and the
surviving mutant evidence; do not label it caught or claim an exhaustive proof.

Combining the independently identified results by mutant name yields 108
caught, 31 compiler-unviable and one surviving, conditionally equivalent
candidate, **across different test commits and feature graphs**. The original
default-graph aggregate remains 89/21/30 and is not replaced. This accounting
is not a clean merged-head rerun, a proof of exhaustive equivalence, or full
25-shard mutation-suite acceptance.
