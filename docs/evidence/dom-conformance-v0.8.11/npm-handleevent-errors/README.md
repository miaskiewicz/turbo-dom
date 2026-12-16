# npm non-callable EventListener policy and exact host

Source `0905d463f180defbccd8dadbe9f41500171c9a89` is based on clean release
`e25a749de15e76aa2f4e37138a3204d0d3c1bc6b`. The original two-row
`dom/events/EventListener-handleEvent-not-callable-after-caught-exception.html`
now passes in spec mode. Chrome mode preserves both pinned Chrome158 failures,
including the exact `expected 1 but got 0` error-count messages. WPT resources,
assertions and names are unchanged. This corrects the host and runtime; it does
not turn Chrome's recorded failures into passes.

The runtime reuses `event-listener-noncallable-operation`, already proven for
Rust. It gets handleEvent once. A real callable receives the listener as this
through captured Reflect.apply. Only a non-callable operation is skipped in
Chrome mode. Spec mode lets the engine create a genuine TypeError. Getter
exceptions still report in both modes. Policy reads private target/creation
Window ownership and private node ownership, never public ownerDocument or
Window.document. Adoption retains the private creation origin. The exact WPT
callback and TypeError now share the actual Node global realm.

The [current Web IDL operation algorithm](https://webidl.spec.whatwg.org/#call-a-user-objects-operation)
requires a TypeError completion for a non-callable operation and preserves getter
exceptions (read 16 December 2026; page last updated 7 December 2026). The
[original native proof](../rust-listener-errors/README.md) remains a historical,
hash-bound native-only milestone. Its bytes and claims are unchanged; this is a
later bounded npm implementation and host proof.

The new fixture declares a real, non-configurable global function named
collectReportedErrors. Runtime close still fails closed, and its error remains
in the receipt. The host admits terminal process disposal only when precisely
that source-matched function, with its exact descriptor, is the sole remaining
new global. Every prior descriptor and the global prototype must match the
captured originals. Private event/current-event/report authority must be revoked,
the document view must be null and a previously owned standalone target must lose
its Window origin. All other cleanup failures remain harness errors. The host
never calls this state restored and never reuses the process.

A terminal receipt also needs parent-observed exit status zero, null signal and
null error code. Raw worker JSON cannot establish it. The battery attaches actual
transport metadata only after checking run.error and exit status; consumer checks
reject missing, failing, signaled or timed-out transport. Controls keep an actual
interval alive: normal captured exit ends the child, while replaced exit yields
an actual outer timeout. The raw otherwise-completed stdout is retained as a
diagnostic and is not scored. Resource arguments are now explicitly required for
all three owned-global worker routes; clean production-CLI replays cover them.

`records.json.gz` retains six clean-source one-variant CLI runs: three exact
fixtures in both modes, twelve original rows, 66 separate deliberate guard rows
and six actual mode receipts. The two older routes retain their original passes
and require restored cleanup. The new route has Chrome [1,1] and spec [0,0].
`controls.json.gz` retains 42 actual worker controls: six healthy, eighteen
assertion mutations, eight provider/label mutations, two spec reporting faults,
four invalid terminal remainders and four real exit controls. Dropping actual
error delivery or returning a foreign TypeError makes both original spec rows
fail, with two real report hits. Those failures remain original WPT results and
are never rewritten or hidden. An extra immutable global or changed declaration
rejects cleanup. The two intentionally blocked exits remain timeouts.

The required normal hook reports 2,461 tests: 2,458 pass, zero failures, one skip,
two existing TODOs; 100% lines/functions and 97.36% branches. Focused runtime plus
registry checks pass seven tests; actual host checks pass seven tests, no skips.
The full local harness has 916 tests: 599 pass, one failure, 316 explicit skips.
That failure is the unchanged old XML conditional-positive unit mock at
xml-conditional-gates.test.mjs:43. It is independently reproduced on clean release
e25a749de, with the same test bytes. It is not a green full-harness claim. Earlier
cleanup/counter/current-event test failures are retained. The final mode-aware
result supersedes the earlier experimental both-pass result, which would have
broken Chrome compatibility.

The packet binds 493 source files and original WPT resources. Chrome rows are
verbatim extracts from the unchanged, separately verified bc12 archive using the
pinned Chrome158 executable. No new Chrome process, native build or full401 run
is claimed. Frozen parser/CSS and approved Promise payloads are reused by hash;
full Rust differences from that build remain explicit in the manifest. The
optional Promise payload is only a normal-hook prerequisite here.

Scope remains three exact provisional routes, dedicated single-use JavaScript
global and synthetic untrusted load. Default VirtualWindow realm limitations,
arbitrary cross-realm callbacks, trusted loading, navigation and complete
Web IDL callback fidelity are not certified. Historical Rust and prior npm proof
bytes are not updated. Run `node verify.mjs --source REPO` for source/hash and raw
semantic checks. Replay with `node replay.mjs REPO WPT_ROOT NEW_OUTPUT_DIRECTORY`
from a clean source checkout and the recorded exact local prerequisites.
