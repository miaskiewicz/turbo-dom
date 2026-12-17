# Tarpaulin 0.37.5 LLVM source mapping correction

`tarpaulin-0.37.5-bound-struct.patch` applies to upstream commit
`94f7cf7662e4b010009a660a03c4c5bd4a5e3b95`.
It changes source analysis and LLVM filename mapping, not runtime counter instrumentation or coverage thresholds.
The original force-cover fallback fabricates zero-hit records for multiline
bound struct-pattern headers and closing syntax when LLVM reports no executable
region there. Actual field bindings and the arm body can already be covered.

The correction removes only standalone wrapper syntax from that synthetic
fallback. It adds no ignore entries: every actual LLVM region remains eligible,
including a region on a wrapper row if a compiler emits one. Fields, guards,
executable bodies, scrutinees, shared sibling rows and inert/empty arms keep their
existing accounting. The patch includes regression tests for these cases, asserting both retained
LLVM eligibility and synthetic force-cover eligibility for executable rows. A
source fallback regression for an uninstantiated match sharing its closing row
with an outer side effect failed before the match-boundary protection and passes
after it.

A native LLVM audit found no executable region at the two affected XML rows.
The historical V4 match-boundary correction passed the full macOS ARM64 native core
gate: 16401/16401, with 710 tests passing and 8 existing ignored tests. The cold
source installer, offline cache hit, and installed-binary controls were also
validated on macOS. Hosted Linux installation and other feature lanes require
their own ordinary CI results; these local receipts do not substitute for them. A negative control with a genuinely unvisited arm still failed the 100%
gate (7/9); adding the missing test made it pass (9/9). The official 0.38.1 tool
was also checked and did not fix the issue. This patch is a local audited
backport, not an upstream release or a claim that other coverage gaps are fixed.

`scripts/install-tarpaulin-ci.py` checks the source archive and patch SHA-256,
applies the patch only after `git apply --check`, runs the upstream source-analysis
tests, and builds with the upstream lockfile. Source, patch, compiler identity and
binary hash are recorded in the installed manifest. External tool builds use an
isolated copy of the environment without product warning/instrumentation flags;
the job environment and strict product dependency checks are unchanged. This
keeps upstream tool warnings from being confused with product warnings. The cache key includes the
installer, patch, Rust toolchain, runner OS and architecture; a bad manifest or
binary hash causes a rebuild. Coverage invokes that verified binary by its explicit path, so a restored global
Cargo subcommand cannot override it. No unmodified official-binary fallback is
allowed.

Cold installation needs GitHub codeload and crates.io access, Cargo/Rust, Git,
and native build dependencies for upstream's test-only coveralls feature (such
as OpenSSL development headers on Linux). Transport failures use four bounded
attempts; a checksum mismatch fails immediately. The binary cache avoids cold
builds on subsequent jobs. A supplied `--source-archive` supports an already
cached/offline source archive, but it must match the same pin. Cargo's dependency
cache must also be populated for a completely offline build. No network failure
can convert a failed install or coverage gate into success.

Run installer integrity tests with:

```sh
python3 -m unittest discover -s scripts -p 'test_install_tarpaulin_ci.py'
```

## Proposed standalone let-else correction

The patch also removes synthetic fallback rows for a standalone multiline
`let ... else {` header. Initializer expressions, patterns, inline body statements,
and enclosing local-statement boundaries keep their fallback. Ordinary if/else
expressions are unchanged. This touches only `analysis.cover`, never the ignore
set or LLVM ingestion: real LLVM hit and zero-hit rows remain eligible.

A native LLVM audit of frozen browser source f19f1755 checked all 37 archived
binaries; 34 contain shadow_slots.rs. Neither header row 80 nor 485 has an LLVM
segment in any binary, while the error/return bodies have real positive hits.
The generic/lifetime source classifier test fails with v4 and passes with this
change; shared executable rows remain force-covered before and after.

Independent source review cleared this addition. A fresh macOS source installer
passed 80 source-analysis tests, the locked release build, an offline cache hit,
and installed-binary controls. The covered control passes 4/4; a genuine missing
else-body and a shared executable-header row each still fail 3/4. Uninstantiated
outer code also remains uncovered. All 313 archive-plus-patch files match the
tested tool source. Hosted Linux and other V5 product lanes remain unqualified.

The fresh frozen f19 browser workflow ran all 2197 tests across 37 binaries with
10 existing ignored tests. V5 measured 33927/34889 (97.24268394%), below the
unchanged 97.6% gate. V4 measured 33926/34934. Exactly 45 zero-hit standalone
else-header rows disappeared; no previously hit row disappeared or became
uncovered. The additional real hit at range_live.rs:164 is a runtime GC-path
variation and is not attributed to this source correction. Both shadow_slots
body hit counts remained exact. This is a mapping fix, not a coverage gate pass.

Earlier core100 receipts above qualify v4, not V5. Complete provenance, raw LLVM
audits, controls and product comparisons are recorded under
`.evidence/shadow-else-mapper-f19/`. No threshold, feature, timeout, inclusion,
or exclusion changes accompany this proposal. Merge remains subject to the
required product qualification.

## Compiler-input and cfg preservation correction

The current CI patch also includes reviewed tool commit
`c941ee5f143c743d4cfd778d7b79da9c9e88ea12`, based on V5. LLVM analysis no longer
uses handwritten feature/cfg guesses to ignore source rows or module trees.
Comma/package-qualified features, extra cfg flags, build scripts and shared-source
contexts cannot erase real LLVM rows through that guess. cfg/cfg_attr tokens on
executable local rows use the same preservation policy.

A complete canonical compiler input union is read from every Cargo artifact's
validated rustc dep-info. Only conventional cfg-bearing external module source
candidates absent from that union lose synthetic fallback. Missing/malformed
proof, custom objects or doctests retain fallback. Live aliases, include inputs
and unused live generics keep it. Inline cfg-disabled generics in compiled files
may conservatively retain fallback; this is not complete cfg precision.

LLVM filename lookup groups every canonical alias, including lexical paths with
parent traversal. All alias mappings are retained in initial and update paths.
Existing explicit coverage-off/test policies and ordinary structural filters
remain. No new LLVM counter exclusion or coverage floor change is introduced.

The reviewed debug binary SHA-256 is
`276a0209fad14125f2807731e88df6f1512ac50b36e52529396e5c77be5791d8`.
It passed 152 library tests with two existing ignored tests and 17 pinned Rust
1.98 compiled controls. In particular, an independently found cfg_attr false
100-percent result now fails 3/4 with its real zero row retained; its positive
sibling passes 3/3 with the hit row retained. Detailed local receipts are under
`.evidence/mapper-cfg-input-controls/`. These are tool controls, not final product
gate passes. Earlier product percentages in this file qualify earlier tools only.

The installer now runs the locked source-analysis and dep-info parser suites and the 17 portable end-to-end
controls against its actual installed release binary before publishing a cache
manifest. A cache without the control receipt flag is rejected. Cold/cache and
product feature lanes still need their own receipts; no historical gate result
is attributed to the corrected tool. The exact guard-comment addition below is a separate reviewed correction in the combined patch.

The source archive has no Git metadata. Upstream coveralls Git-information tests
therefore require a real Git checkout and are outside the archive installer
filters; they passed in the reviewed source checkout. A first cold attempt that
unnecessarily ran all library tests retained its Git-metadata failure. The
installer keeps the original source-analysis filter, adds the dep-info parser
suite, and runs all 17 compiled controls against the installed release binary.
Python assertion optimization is removed from this child environment so the
control checks cannot silently disappear; the product environment is unchanged.

## Exact reviewed unreachable guard comments

The combined tool source is `c225454365c43443280ab04044c910b8a6d48bcc`, composing
CFG correction c941 with guard directive 654d88c without broader eligibility.
The independently reviewed debug binary SHA-256 is
`59aaa148f456aa0c6c2c286f8a950ed7bf05a49e227cab9a570f4c647fa82cf1`.
It passed 155 library tests with two existing ignored tests, the 17 CFG controls,
102 independent parser cases and four compiled guard controls.

A standalone `// tarpaulin::unreachable: reason` immediately preceding an exact
single-line constant None/false defensive return or qualified enum-variant arm
may exclude only that line's zero-hit record. Reasons require explanatory words
and a narrow ASCII syntax. Calls, mixed code, guarded/binding arms, malformed
reasons, cfg/test/unknown attribute contexts and cfg macros are rejected.
Positive, mixed and unknown evidence remains. Eligibility is per-lane LLVM line
coverage only and application follows all that lane's merges. This is an
explicit reviewed exclusion, not automatic semantic proof or a function skip.

Fresh same-source unfiltered CFG-only versus combined reports were compared for
all four guard fixtures: exactly the annotated zero row disappeared in two
cases; no other row or count changed. A marked positive row remained, and both
unannotated real-zero cases still failed 100 percent. Receipts are under
`.evidence/mapper-combined-controls/`. These are focused tool qualifications,
not product gate receipts.

The installer also requires all four exact-guard controls on its actual release
binary before publishing a cache manifest. Seven product comments in layout
value parsing were independently reviewed at exact source SHA-256
`f251945e20ab839880a322973f8243ba1dff1f7a572a7ddd0f8451090fb068e1`.
Their upstream parser/constructor/control-flow proofs and exact eligibility are
recorded under `.evidence/astra-unreachable-review/proposed-value-comments-corrected/`.
Only those seven comments accompany this integration. No runtime statement,
coverage floor, feature selection or timeout changes.

## Compiler-proved inactive inline macro fallback

Reviewed tool source `ee388dbdd4d3970546ced6019ffd3dde721c7ac1` adds only fallback
precision for a standalone cfg(feature) attribute followed by a standalone
semicolon macro. Canonical compiler dep-info supplies every artifact's feature
context for each physical input, including cross-package aliases. Absence of the
feature in all complete contexts proves this pair inactive. Shared rows, aliases
crossing the candidate set, unknown ancestors and incomplete proof keep fallback.
Custom compilers/wrappers, feature flags, response files and feature-emitting build
scripts disable inference. LLVM ingestion and existing ignores stay unchanged.

This source passed 158 library tests (two existing ignored), all 17 prior CFG
controls, four guard controls and 12 new inline controls. The latter cover active
uninstantiated generics, counted code, flags/config/build scripts/response files,
wrappers, shared rows, cross-package live contexts and proc-macro ancestors.
Internal/crossing alias unit controls also pass. The installer runs the 12 new
controls on its actual release binary and requires their receipt in cache identity.
Focused receipts: `.evidence/mapper-inline-cfg-controls/`. Product gate results
remain separate; no old result is attributed to this tool.


## Compiler-proved inactive inline modules

The patch also removes synthetic fallback strictly inside inline modules whose
standalone cfg attribute has a missing positive feature, directly or within an
`all` conjunction. The same complete compiler feature union and fail-closed
provenance checks apply. Boundary rows, crossing aliases, unknown attributes and
unknown conditions retain fallback. LLVM hit and zero-hit ingestion is unchanged;
no ignore or coverage floor changes accompany this correction.

The installer requires 14 additional compiled controls on the actual installed
release binary before publishing its cache manifest. These cover live unused
and counted code, a real unvisited LLVM branch, active/inactive shared-source
contexts, live shared boundaries, proc-macro rewriting and injected feature flags
through configuration, build scripts, response files and wrappers. Cache identity
requires the new nested-control receipt. Tool qualification is separate from
product gates; no earlier product result is attributed to the corrected tool.


## Exact annotated error-return groups

The combined patch supports narrow, explicitly annotated enum-error returns,
including a directly proved local zero-argument factory. It requires compatible
LLVM function/profile identity, an actually executed code region in the same
function and source alias, and zero evidence over every candidate row. Overlap,
missing/ambiguous evidence and uninstantiated functions keep the group counted.
This is explicit marker eligibility, not proof that any product error is unreachable.
Each product annotation still needs independent invariant review.

The installer requires ten portable error-group controls on its actual installed
release binary. These pin marked absence, positive hits, unmarked and generic
zeros, neighboring misses, ordinary executed paths and gate exits. Local paired
controls against the approved d7 binary additionally prove no other row or count
changes for those exact fixtures; the portable smoke alone makes no such claim.
No product annotations or coverage floor changes accompany this tool integration.
