# Native token lookup

#614's re-scoped change is DOMTokenList.contains only. The existing public V8
primitive Fast API shape is reused; no new fork or typed-array argument support
is needed. The common DOMTokenList method also serves part/rel/sandbox lists.
The five previous primitive fast entries remain in place.

The independent Chrome 158.0.8127.88 control has 38 rows. The old native path has
three mismatches: string coercion that changes, removes or adopts the owner reads
the old token set. The new slow path validates the receiver, coerces its argument,
then resolves the owner's current document and attribute. Symbols and missing
arguments throw TypeError. The optimized overload receives Latin-1 bytes, copied
before any scope/GC activity. Namespace identity is exact; splitting uses only
HTML's five ASCII whitespace characters. The two-byte fallback preserves UTF-16,
including lone surrogates. No public Function.toString or DOM prototypes outside
the ordinary method definition are patched.

Eight real native unit tests pass. They prove optimized fast entry, object and
two-byte fallbacks, literal 63/64/65-character tokens, bad brands, host retirement
within coercion, pending termination, foreign ownership/GC/pending mutation, and
real startup-snapshot references. The clean current-document gate performs 100
actual fast calls with zero lifecycle flushes. A separate foreign-document case
retains pending delivery. Initial zero-flush fixtures used a mutating attribute
and then the independent installer, which restores the ambient document scope;
those failed logs remain. The final fixture uses parser-built attributes and the
same current-document installer as the existing clean-read gates, with an
explicit precondition that the native state is clean. The assertion was retained.

Actual source-specific unit LLVM maps cover 109/109 changed production lines and
26/26 mapped branch outcomes. Test-only counters and inline tests are not shipped
and are outside the production denominator. The embedded JS method definition is
covered 1/1 changed line; it introduces zero JS branch arms. No production
exclusions or gate changes are used. MC/DC is not measured. Clippy and format pass.

## Registration invariant

The caller passes the engine namespace from its existing checked bootstrap scope,
so the new module does not repeat an optional namespace lookup. Its native method
template has remove_prototype set, no parent, accessors, property list or prototype
provider. In the pinned V8 implementation, InstantiateFunction skips prototype
creation and ConfigureInstance immediately returns the new function when those
lists are empty. There is no recoverable empty-result path for this particular
template; allocation failure is fatal. The invariant is documented at the expect,
and the unit test also constructs it while a real host termination is pending.
This is not a general claim that arbitrary FunctionTemplate::GetFunction cannot
fail. Reviewed upstream source and the unchanged fork patch inventory support it:
[V8 InstantiateFunction/ConfigureInstance](https://github.com/v8/v8/blob/15.8.62.31/src/api/api-natives.cc),
[V8 FunctionTemplate::GetFunction](https://github.com/v8/v8/blob/15.8.62.31/src/api/api.cc).
The reviewed source copy and raw unit maps remain in the persistent evidence path.

## Original WPT

The already-selected dom/nodes/Element-classlist.html is executed unmodified with
all 1,420 original assertion names. Pinned Chrome, both native modes and all four
npm parser/mode pairs pass. One expected-failure delivery control deliberately
fails before the original source, and its exact result is required. It is not
included in the 1,420 original tests. All seven complete reports are archived.
These are not new DOM variants and give zero credit toward the later 200+ expansion.

The npm host owns one real Node global in one fresh child process. Original var
bindings cannot be restored in that global. The reviewed host therefore uses
process exit as disposal, after its full result has drained to stdout. It validates
the actual parser, window/global and Array intrinsic identities and the canonical
runtime MutationObserver/takeRecords behavior. No fake observer or rewritten WPT
source is used. The original cleanup error and failed single-write attempts are
retained as harness failures.

Native timeouts at 15s and 60s came from testharness.js building its HTML results
table, confirmed by a one-second native stack sample and its Output implementation.
Only that report UI is disabled, matching npm. All original callbacks/results and
failure proof remain. The complete native file then finishes within the original
15-second budget, restored in the final runner. These are focused cohort receipts,
not a promotion of the guarded 401-variant release battery.

## Paired microbench

One coordinated quiet ABBABAAB sequence uses matched actual native debug probes
with the same SDK, guest JIT and five primitive lookup workloads. Each position
checks 5,000 warmup and 20,000 measured results per case: 800,000 measured lookups in
all. This is not a release-build or whole-Vitest speed claim.

| case | old median ms | new median ms | less time |
|---|---:|---:|---:|
| small hit |187.469|132.080|29.55%|
| small miss |186.848|126.337|32.38%|
|128 tokens |1147.687|941.800|17.94%|
| Latin-1 |178.883|122.929|31.28%|
|70-character token |210.337|172.397|18.04%|

Per-process median peak RSS was 111,575,040 old versus 103,505,920 new bytes across
four processes each. Raw CPU/RSS records are archived; these few memory samples
are observations, not a general memory guarantee. Source and artifact hashes,
all eight positions and all result checks are retained. Profiling was disabled.
