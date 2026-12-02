# Native focus-removal lifecycle (#587)

The primary oracle records 44 public cases and their 44 paired inverses without any
`activeElement` read. The raw Stable Chrome receipt preserves event order, class,
constructor, trust/composition flags, paths, related targets, connectivity, owner
identity, handler reentry and document/shadow/frame focus state. Its source and
receipt digests are checked by the native comparison; no expected event is synthesized.

The reviewed desktop reference is Chrome for Testing 158.0.8127.88, V8 15.8.62.31,
macOS ARM64, executable SHA-256
`61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`.
The collector fetches current official Stable metadata for every recording and
refuses a runtime, source, binary or channel mismatch. All page requests are blocked.

`chrome-stable-formatted.json` was recorded through the standard source-allowlisted
wrapper. To record another immutable version from the repository root:

```sh
PLAYWRIGHT_CORE=/absolute/reviewed/playwright-core \
BIOME_BIN=/absolute/reviewed/biome \
CHROME_EXECUTABLE=/absolute/reviewed/Chrome \
bash scripts/agent/record-chrome-control.sh \
  crates/turbo-dom-browser-env/tests/oracles/focus-removal-587/collect.mjs \
  /absolute/new/output.json
```

The collector rejects an existing output. `--pin` is an optional explicit override;
its default is the repository's reviewed pin. Preserve receipt and probe bytes
together before making a new source revision. The earlier unexecuted draft is no
longer used as an expectation. Development recordings and native failures are
retained locally under `.evidence/focus-removal-587/`, including the initial real
Chrome recording and the native causal RED, the discovered adoption/collection
panic and its stack, and the earlier broad run's dialog/interest failures.

## Observed behavior and boundaries

Ordinary remove/replace/append-move operations blur before detachment; a listener
therefore sees a connected node and the fallback active element. `moveBefore`
preserves focus. Reentry can move or adopt the node, making the outer removal throw
`NotFoundError`; its pending focusout still follows the real node into its current
owner and realm. Direct `adoptNode` and cross-document insertion have different
focusout timing. `document.open` removes the listeners without removal focus events.
Native iframe retirement clears descendant focus silently, while a normal focus
transfer out of an iframe emits the child's focus events. These claims are scoped
to the recorded cases, not to all focusability, iframe navigation or default-action
semantics.

`../focus-removal-587-boundaries/` records independent callback-boundary controls:
a pending iframe can be removed/adopted during parent blur; an insertion destination,
source or reference can move during source blur. Native replays include snapshot
startup and forced V8 GC plus bounded native storage collection inside handlers.
Collection tests assert that their injection sites execute and that native nodes
are actually reclaimed. They do not weaken collection budgets, version contracts,
wrapper identity or invalidation.

The driver uses a bounded virtual clock. No wall-clock parity or performance result
is inferred. Final focused and broad gate receipts are recorded separately; a
partial or failing development run is never a release acceptance result.

The shadow-path control contains 14 recorded cases, including paired noncomposed
events inside nested closed roots. An input is adopted during capture, and later
listeners must keep the dispatch-time composed path even after collection. The
retained representation uses O(path entries + distinct enclosing closed scopes)
storage; enclosing scopes may extend beyond a noncomposed event's stopped path.
Its shared scope lineage replaces a quadratic per-entry visibility matrix.

## Ownership and reentry guards

The native event factory is captured during installation and removed from the
guest global surface. It initializes native `FocusEvent` records without consulting
author-replaced constructors. A private removal-origin bit distinguishes removal
cleanup from an ordinary focus transfer; public event initialization and replay
cannot manufacture that native cleanup path.

Every callback boundary retains genuine wrappers and resolves their current owner
and connection again. Insertions validate their source parent and replan against
current destination/reference/replacement identities after blur. The Chrome control
includes the distinction between a removed insertion reference (an exception) and
an adopted replacement (successful replacement at its current parent). A focus
transition generation prevents an older transition from overwriting a nested one.
Frame focus uses reciprocal V8-private document/frame edges rather than author
properties or process-wide strong roots.

Shared dispatch snapshots genuine event-path wrappers and closed-scope membership
before callbacks, so adoption plus native collection cannot turn saved source
handles into aliases of unrelated destination nodes. The current-owner scope is
limited to postdispatch focus/interest observation; this change does not assert
new generic click/form default-action adoption semantics.

## Earlier implementation validation

The later combined candidate and direct watchdog continuation fix are recorded in
[`focus-removal-587-acceptance.md`](../../../../../tools/parity/evidence/focus-removal-587-acceptance.md).
The counts below belong to the original focused implementation.

On the frozen implementation, all nine focused native tests pass: normal and
snapshot replay of the 88 primary, 24 boundary and 14 shadow cases, plus bounded
collection inside their callback controls. The full `host-internals,test-support`
library suite passes **993 tests, zero failures, six existing ignored tests** in
each of normal and `TURBO_DOM_SNAPSHOT_PATH=1` startup. Cargo formatting and
all-target browser-environment Clippy with `-D warnings` also pass.

The source identity, log hashes, causal failures and final gate receipts are
preserved locally in `.evidence/focus-removal-587/FINAL-VALIDATION.json`. These are
correctness results on the reviewed local macOS ARM64 SDK, with unchanged gate
limits; they do not establish performance or other-platform acceptance.
