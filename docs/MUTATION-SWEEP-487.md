# Mutation sweep #487

Mutation testing is separate from ordinary `CI`. A green `ci.yml` run establishes
its test, coverage, complexity and artifact gates; it does not establish that
mutants were caught. Neither workflow publishes packages.

## Current workflow and inventory

[The workflow](../.github/workflows/mutation-sweep.yml) runs on pull-request
events that touch its listed source/tooling paths, or by manual dispatch. There
is no branch-push trigger. Manual `mode` defaults to `pilot`; a PR has no mode
input and uses `scripts/mutation-sweep-plan.json`, currently `full`. Manual
`target` can be `all` or one named file. No extra full sweep is implied by a
manual ordinary-CI dispatch.

The committed plan records inventory reference
`702e2e317521a8671d275641334af4abb0d28c3a`:

| Target | Expected mutants at that reference | Full shards |
| --- | ---: | ---: |
| event_handlers | 47 | 4 |
| worker_scope | 23 | 1 |
| trusted_types | 107 | 2 |
| paint_png | 1,103 | 18 |
| paint_svg | 442 | 6 |
| Total | 1,722 | 31 |

The [source-specific inventory review](evidence/mutation-inventory-702e2e317.json)
records all five pinned-tool lists and the exact PNG/worker remote inventories.
PNG's 18 actual shard selections cover all 1,103 names once (17 shards of 62 and one of 49).
Worker scope remains one shard for its 23 names. The inventory review changed
no concurrency or 32-job ceiling, and no new mutation is excluded. This review lists
mutations only; it does not claim a baseline or mutant execution passed.

These are plan inputs, not fresh results. Every actual inventory must match its
reviewed count and contain no duplicate names before a baseline or mutant runs.
The pilot uses one shard per file and the tool's deterministic slice selection
with a limit of five mutants per target; retained inventories establish the
actual number selected. Do not copy a historical pilot count onto new source.

The workflow pins Rust 1.98.0 and cargo-mutants 27.1.0, allows at most eight
concurrent shards, and bounds the sweep step to 45 minutes within a 60-minute
job. The extra job time covers setup and raw-artifact upload, including a failed
or interrupted sweep; it does not extend an individual mutant's limits. The plan
validator allows 1–24 shards per target and at most 32 jobs in total. These caps do not make a timeout a successful result. Review measured
baseline/build/test cost and survivors before changing the plan.

### Trusted Types step-budget diagnosis

The `trusted_types-0` shard in [run 50231405200](https://github.com/miaskiewicz/turbo-dom/actions/runs/50231405200)
hit the former 32-minute step limit while still making progress. Its successful
no-run baseline took 109 seconds. The all-targets baseline tests took 1,294.62
seconds in total, including the library's 2,057 passing tests and 10 existing
ignores in 1,211.79 seconds. The filtered primary baseline passed all 18 tests in
3.33 seconds.

Of 54 scheduled mutants, 40 had completed when the step was cancelled: 18 were
caught and 22 were unviable; none of those completed outcomes was missed or timed
out. Their build phases totalled 446.84 seconds and their test phases 68.08
seconds. The longest completed mutant build was 13.98 seconds; the longest test
was 6.52 seconds. The next `units -> Some(vec![1])` mutant was compiling at
cancellation. This is accumulated baseline and mutation work, not evidence of a
stuck test. The 14 unresolved outcomes, including the active mutant, remain
incomplete and cannot be accepted.

The authorized 45-minute step budget gives headroom beyond that measured partial
run, with 60 minutes for the whole job; the shard still has to finish. The 300-second primary test/build limits, computed
full-fallback budget and 900-second fallback ceiling remain unchanged. Trusted
Types stays at two shards; the eight-way concurrency and 32-job matrix caps also
stay unchanged. A future survivor or timeout still fails acceptance and requires
its raw result to be reviewed.

The retained artifact is `mutation-487-trusted_types-0`, ID `17200445273`; its ZIP
SHA-256 is `1cbd6b5a5e6e2ddc1609fa2bab79b7b83d9845ac68d4469fea9b6b3417f47c1c`.

## Historical results

The v0.8.5 runs 44573588337 / 44573593907 used `main` checkpoint `59d9d650`.
SVG had 411 mutants; four primary survivors were caught by a separate local
full-suite replay after the CI fallback timed out. PNG had 905 primary catches,
16 compiler-unviable mutants and eight primary survivors: six were caught by
full-suite tests, while two unsigned `> 0` / `>= 0` equivalents were removed by
using `!= 0` with behavior controls. The later PNG inventory was 925. These
outcomes apply only to those recorded sources; they are not current plan counts.

The completed v0.8.8 sweep accounted for 1,653 configured mutants across 31
shards in [run 46878532222](https://github.com/miaskiewicz/turbo-dom/actions/runs/46878532222).
See [the v0.8.8 release notes](../tools/parity/README.md#historical-checkpoint-notes). That receipt does not certify
subsequent 0.8.10 changes. Preserve source, dependency, compiler and SDK identities
when comparing or replaying outcomes.

## Evidence and fail-closed execution

Each job records the exact commit/tree, source and test hashes, lockfile and
effective Cargo metadata, compiler/tool versions and the V8 archive hash. The
browser jobs use the exact locked Rust-only fork and its permanent checksum-pinned
patched SDK and matching bindings, as ordinary CI does. No untracked local path
override enters the graph. Current mutation targets contain no production feature-gated blocks;
browser jobs enable host-internals/test-support and raster jobs use defaults.

1. Build the unmodified package's **all-targets** tests with `--no-run`, then run
   them in a separate timed command. Build/Test argv, logs and elapsed durations
   are separate; compile time is never included in the fallback timeout model.
   No mutation starts if that baseline fails. Warning capping applies equally to baseline and mutants only;
   ordinary strict Clippy remains independent and unchanged.
2. Run the deterministic file/shard using `--in-place --no-shuffle --timeout 300
   --build-timeout 300 --baseline skip`. In-place execution is inherently serial;
   version 27.1.0 rejects an explicit `--jobs` together with `--in-place`, even
   when its value is one. `-C --lib` restricts both build
   and test phases; passing `--lib` after the tool's `--` would restrict only the
   test phase in cargo-mutants 27.1.0 and waste relinking integration binaries.
   Browser primary runs filter to `handler`, `worker_scope::` or `trusted_types::`
   respectively, after an additional exact filtered unmutated baseline that must
   execute at least one passing test (zero selection fails before mutating). The pilot
   showed the unrelated full browser lib suite alone can take 170–355 seconds,
   so repeating it for every relevant helper mutation would dominate the sweep
   and can exceed the fixed 300-second mutant timeout even without a mutation.
   Raster primary runs retain the complete library suite and add the existing
   `multicol_rule_chrome` control and public rule-progress integration targets;
   PNG also includes `paint_memory` allocation assertions. No primary survivor is
   accepted merely because it is outside these filters: step 3 still runs it
   against all targets without any filter.
3. Retry every lib-suite survivor against the full all-targets tests, selected by
   its exact escaped name. All-targets baseline was already verified in step 1.
   Only this unfiltered fallback's test budget is `max(300, ceil(2*T + 30))`,
   where `T` is the observed successful unmutated **Test** command duration after
   the completed no-run build. Missing/malformed/zero/nonfinite or combined-phase
   timing is rejected. A computed budget above 900 seconds fails for review
   instead of silently clamping. Primary mutant test timeouts remain 300 seconds;
   neither production/test-source timeouts nor any quality floors are raised.
4. Require one outcome and nonempty raw diff/log for every selected mutant. A
   caught mutant passes. Unviable mutants retain compiler evidence separately.
   Misses, timeouts, unexpected successes, unknown outcomes, missing records or
   source-restoration failures fail. There are no equivalence allowlists.
5. Always upload raw inventories, baselines, diffs and outcomes, including misses.
   Aggregation rejects overlapping/missing shards, mixed revisions and partial
   full-file coverage. A pilot's result explicitly says `complete_scope: false`.

Any equivalent mutant needs an individual source proof and review; this runner
does not silently exempt it. Any genuine survivor needs a behavior assertion or
implementation fix and a retained red/green receipt. Then rerun its exact mutant.
Acceptance requires all five full inventories on one reviewed source graph. The
source reference in the plan is an inventory checkpoint, not a result or proof
that the current release head was mutation-tested. Earlier runs retain their
original source and dependency identities; changes require a fresh inventory
review rather than reuse of old counts or relabeling historical outcomes.

## Commands

```sh
python3 -m unittest discover -s scripts -p test_mutation_sweep.py
python3 scripts/mutation_sweep.py matrix --mode pilot
python3 scripts/mutation_sweep.py matrix --mode full

# Use a committed clean worktree and a private persistent target directory.
CARGO_ENCODED_RUSTFLAGS=--cap-lints=warn \
  python3 scripts/mutation_sweep.py run --target worker_scope --mode pilot \
  --shard 0 --shards 1 --output .local-work/mutation-487-worker-pilot
```

## Exact replay selection and bounded rechecks

cargo-mutants 27.1.0's `StructField` visitor pushes those mutants directly rather
than applying its usual name-regex filter. A real PNG replay requested 25 names
but `--re` alone selected 37, including 12 unrelated struct-field deletions.
The runner therefore adds a source-matching `--in-diff` line mask, which the tool
applies to every mutation genre after discovery. This mask is explicitly a
selection aid, not a claimed Git change, and does not edit production source.

Before compiling a replay, `--list --json` must return exactly the requested name
set, with no duplicates, omissions or extras. The actual pinned tool selected
exactly 25/25 in the PNG reproduction after adding the mask. If a same-line
collision still prevents exact selection, the runner stops for review; it never
silently drops a mutation genre or accepts unexpected outcomes. The full primary
inventory remains unchanged. Python tests cover exact selection failures and
source-matching line-mask generation.

`workflow_dispatch` can select one `target` (default `all`) with `mode: full`.
It runs that file's complete existing shard plan, without restarting unrelated
files. A per-file aggregate validates its explicitly requested complete inventory but
keeps `complete_scope: false`; the default all-target aggregate still requires
all five inventories on the same acceptance graph. Existing matrix
ceilings, deadlines, unfiltered all-targets fallback and quality floors remain.

Local native validation must use a target directory owned by its worktree.
Parallel worktrees sharing a Cargo target directory can overwrite identically
named package binaries; a Cargo build lock does not establish attribution of a
later test invocation. Recovery records source and binary hashes, uses its own
APFS-cloned cache, and cleans only that private target's workspace artifacts
before validating. Never clean another worktree's or a shared target directory.

A completed primary shard now writes `source-after-primary.json` and
`primary-summary.json` before any expensive full fallback. Source restoration
must match exactly at that boundary. These receipts preserve which primary
mutants were caught or compiler-unviable even if the later bounded fallback is
interrupted. Primary misses/timeouts are not acceptance: the ordinary summary
and project aggregate remain failing until every selected mutant is resolved.
