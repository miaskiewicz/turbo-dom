# Tarpaulin 0.37.5 LLVM source mapping correction

`tarpaulin-0.37.5-bound-struct.patch` applies to upstream commit
`94f7cf7662e4b010009a660a03c4c5bd4a5e3b95`.
It changes source analysis, not runtime instrumentation or coverage thresholds.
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
The reviewed match-boundary correction passed the full macOS ARM64 native core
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

This addition is experimental pending independent review and fresh product gates.
Earlier core100 and cold-installer receipts above qualify v4, not this addition.
Compiled controls and exact tool hashes are recorded separately under
`.evidence/shadow-else-mapper-f19/`. No threshold, feature, timeout, inclusion,
or exclusion changes accompany this proposal.
