# #588: restart invalidated stateful selector projection

Base: `f03ee8c2c5a6b1a0a22b08bbbd41bb23e8dd305c`, isolated branch
`codex/588-selector-projection-draft`.
Issue: <https://github.com/miaskiewicz/turbo-dom/issues/588>.

Status: final-source normal, snapshot, strict and unchanged-floor coverage gates
passed. Durable receipts and logs are under `.evidence/selector-588/`, including
`FINAL-HANDOFF.json`. No release or public Chrome query-time reachability claim
is made.

## Causal witnesses

The unchanged-production host-injected baseline passed descendant adoption but
failed three controls: insertion of a newly checked candidate, sibling reorder
after `:scope` path capture, and a later classifier reaction invalidating an
earlier popover replacement. Each validates reaction timing after enumeration,
selector conversion exactly once, unchanged receiver ownership, exact wrapper
identity, and a correct subsequent fresh query. Baseline receipt and logs:
`/private/tmp/selector-588-baseline/RESULT.json` and `BASELINE.log`.

All three RED witnesses pass with the new complete-attempt restart. These tests
inject native pending reactions directly; they do not establish whether public
Chrome APIs can create that precise query-time callback state.

## Attempt receipt and ownership

One attempt captures native document ID, unique `DomState.serial`, full native
`Tree.version`, existing CSSOM/live-state revisions, and a private volatile-state
revision. This is a synchronous attempt receipt, never a retained cache key.
The serial prevents an equal version in a replacement tree from passing; full
version retains storage/collection invalidation rather than relying only on a
connected-tree checkpoint. Existing live-state revisions cover IDL-only form,
popover and dialog state.

Form and interest projection check after candidate wrapping, classifier calls,
and returned-array access, before interpreting wrappers as handles or making
current-tree structural paths. Foreign wrappers are refused before their handles
can index the active tree. The complete pipeline checks its original receipt
between stages and after the existing reentry test hook.

`Complete`, `Restart` and `Unavailable` remain distinct. An invalidated attempt
discards every partial replacement. Public queries and strict native preparation
share the existing owner-aware eight-attempt budget over the already converted
original selector. Exceptions and termination leave without retry. Strict native
preparation records its public stamp only after the successful complete attempt;
there is no retry anchored to an adopted stale numeric handle.

## Volatile state and lifecycle ordering

Interest source membership and owner-key writes advance the private revision
before changing state, including the active insertion before `show` reads native
connectedness. Every engagement notification advances even when its Boolean is
unchanged. View-transition active/type writes advance at `set_active`. Existing
public `SelectorStateStamp` equality and `is_volatile` contracts remain unchanged.

The interest prewrite marker is a raw `ext!`-registered callback that only advances
a numeric thread-local cell. It does not decode arguments, read owners, invoke
V8, or enter the ownership wrapper. The bootstrap captures it lexically and deletes
its temporary global; the existing private interest hook retains the closure in
normal and snapshot installs. No guest node or host root is retained. Its revision
is monotonic across installs and contexts, avoiding reset/ABA; unrelated context
writes conservatively invalidate an outstanding attempt.

The ordering inverse proves that a raw marker leaves pending custom-element work
queued (count 0), while the wrapped binder delivers it immediately (count 1).
Both reach count 1 at the next original `document.body` getter. Thus the final
marker adds no native lifecycle flush. The earlier wrapped-marker full normal run
is preserved separately as a pre-final candidate, not final acceptance.

## Executed focused controls and qualifications

Final raw-marker source: seven focused controls pass in normal startup and seven
in snapshot startup. Two interest/view-transition private-revision/public-stamp
controls pass in each mode. Logs: `/private/tmp/selector-588-raw-marker/`.
Stationary-receiver exhaustion checks eight attempts, one conversion, a RangeError,
and successful recovery after the mutator is disarmed.

The proposed primitive-comma `Symbol.split` hole was disproven: ORIGINAL
production split preserves invalidity with zero author hook calls. The speculative
manual scanner was reverted, leaving `form_controls.js` unchanged. The poison
control remains an unchanged-behavior inverse; the old `POISON-RED.log` filename
contains a GREEN result and must not be described as causal RED.

Final broad normal and snapshot gates each passed 1,245 tests with zero failures
and six existing ignores (991 library tests plus integration/doc tests). Each
used one Cargo job and one test thread. Strict all-target Clippy (`-D warnings`),
full rustfmt and the existing Rust/JS complexity gates passed.

Coverage passed at 97.6444479053107%: 25,079/25,684 lines, above the unchanged
97.6% floor. Its instrumented suite also passed 1,245 tests with the same six
ignores. It used one Cargo job, four test threads and an isolated target/TMPDIR,
with the exact CI browser-env features, include pattern and 2400-second binary
timeout, on macOS ARM64 LLVM/tarpaulin 0.37.5. This is not Linux release-matrix
acceptance. Every final gate checked unchanged browser-env source hashes.

The first Clippy attempt stopped before linting because a Cargo wrapper did not
forward its local V8 patch through the plugin. It is preserved as a tooling
preflight invalidation; the corrected explicit-patch Clippy gate passed. No floor,
exclusion, timeout, guard or test expectation was weakened. No performance
measurement, new V8 source build, PR, tag or publication is part of this change.
