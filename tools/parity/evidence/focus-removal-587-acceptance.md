# Focus-removal acceptance and direct watchdog continuation (#587)

This audits the combined candidate `52ab5385876d9b4b07644f3835819b890ccd290f`
(tree-identical to published branch commit `b2c3405e56f23868be861a52e61ba6d83605126d`)
and fixes one additional native interruption defect. It does not claim release
integration, downstream application acceptance, universal focusability, timing,
or another platform's coverage.

## Acceptance map

| Required boundary | Preserved control |
| --- | --- |
| Direct/ancestor removal, removeChild, replacement, markup/text setters | `focus_removal_587_compare`: 88 full expected objects, including 44 paired no-activeElement-read cases |
| Ordinary same-document moves versus state-preserving moveBefore | Primary public operation matrix, including same-parent moves |
| Cross-document adoption, listener edits and nested refocus | Primary and 24 boundary cases, plus native owner checks after real collection |
| Open/closed shadow focus and dispatch-time paths after adoption | 14 shadow cases; normal/snapshot and positive native reclamation |
| Event order, relatedTarget, connectivity, activeElement inside handlers | Complete independent Chrome objects; no expected event synthesized |
| Reentrant removals, failed mutation and unfocused inverse | Primary matrix, 33/36/86 continuation receipts and observer-interest inverses |
| Remove-all semantic snapshot versus physical removal exactly once | Seven coverage boundaries, five old-child inverses, two once-only controls; normal/snapshot |
| Native callbacks, adoption/GC, interruption and later recovery | Trusted insertion/consumer/notification controls and four direct watchdog regressions |

The actual public controls retain Chrome for Testing Stable `158.0.8127.88`,
V8 `15.8.62.31`, macOS ARM64, executable SHA-256
`61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`.
These are immutable historical identities. This audit did not launch Chrome,
record a new oracle, relabel an old recording or alter an expected public result.
Collectors in the preserved evidence checked official Stable metadata before
recording; a future recording must independently repeat that check.

## Additional causal defect

The typed insertion/remove-all path already retained a local V8 TryCatch across
focus disconnection. Direct `removeChild`, `remove`, `innerHTML` and `textContent`
called the same lifecycle without checking its caught interruption before writing
the native tree. A real host watchdog called during blur interrupted the guest
caller, but all four routes still changed children and queued a mutation record.

The exact independent RED state was
`[target.parentNode===destination, destination.firstChild===target, childCount, recordCount]`:

| Operation | Original result | Required interrupted state |
| --- | --- | --- |
| removeChild / remove | `[false,false,0,1]` | `[true,true,1,0]` |
| innerHTML / textContent | `[false,false,1,1]` | `[true,true,1,0]` |

The fix reuses `dom_mutations::disconnect_for_removal` at those four direct
call sites and returns before physical mutation if its existing TryCatch reports
caught or active termination. It retains the original interruption rather than
substituting a new exception. It does not undo independent writes already made
by a listener, retry an operation, or change ordinary listener-exception policy.
The helper's visibility changes only within the binding implementation.

Four independent regressions assert the actual watchdog interruption, unchanged
native children and observer records, then cancel the host interruption and
successfully refocus/remove the original object. Every regression executes both
normal and snapshot startup. These are native embedder robustness controls:
Chrome page JavaScript has no equivalent host cancellation API, so they are not
presented as new Chrome comparisons.

## Exact evidence and limits

`/private/tmp/issue-587-focus-finish/SOURCE-AUDIT.json` verifies all 3,116 files
in the preceding coverage manifest against candidate 52ab5385, every recorded
receipt/log/runner hash, and tree equality with b2c3405e. That parent coverage
run passed 1,279 tests, zero failures and six existing ignored tests, with
26,599 / 27,253 lines = 97.60026419109823% at the unchanged 97.6% floor.
Its margin is tiny and it applies to the parent source only, on macOS ARM64 LLVM.
It is not coverage acceptance of this new runtime fix or the eventual merge.

Fresh causal logs live under `/private/tmp/issue-587-focus-finish/`:
`RED-EXACT.log` has all four original physical-state failures;
`GREEN-EXACT.log` has four passing final regressions;
`FOCUS.log` has 39 passing focused tests, zero failures/ignored;
`COMBINED.log` has both normal/snapshot selector/focus interaction tests passing.
The latter two filters overlap; their counts are not added as distinct tests.
One Cargo job and one test thread used the canonical checksum-pinned local
V8 158 SDK. Existing assertions, control bytes, budgets, timeouts, exclusions,
coverage floors and complexity ceilings remain unchanged.

Before umbrella integration is accepted, run full normal/snapshot binding gates,
strict Clippy/fmt/complexity, final-source coverage at the existing floor and
appropriate downstream consumer checks on the actual merged graph. Coordinate
with #588 selector audit and any #589 binding additions; do not duplicate or
selectively cherry-pick already inherited focus/selector implementation commits.

The focused candidate also passes all-target binding Clippy with `-D warnings`,
Cargo formatting, and the configured Rust/JS complexity commands. The Rust
command retains its existing browser-env exclusion and `--max 9`; that pass is
not represented as a newly broadened scan of the binding. An initial invocation
could not locate installed `cc-check`; adding its existing Cargo bin directory
to PATH made the unchanged command pass. No tool/floor/exclusion was changed.
