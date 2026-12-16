# Bounded npm owned-global Window proof

The two exact routes `dom/window-extends-event-target.html` and
`dom/events/event-global-set-before-handleEvent-lookup.window.js` now run on
Node's actual JavaScript global, initialized by the runtime as a genuine Window.
The original WPT bytes and assertions are unchanged. All four original rows pass
in each policy and match the retained Chrome 158.0.8127.88 baseline exactly.

The Window has private listener, document, current-event, error-reporting and
creation ownership state. Its genuine Window prototype inherits the unchanged
raw EventTarget prototype. Constructor identity and Node prototype hooks stay
unchanged. Nullish receivers use this actual associated global. Standalone
EventTargets inherit this Window's private policy and origin. Ordinary Window
creation before, during or after the single-use owned lease is rejected; normal
module realms that never request an owner retain their existing behavior.

The host is limited to one dedicated process and these exact sources. It admits
captured original methods and actual runtime brands, verifies native Node Error
identity and rejects a genuine foreign-VM TypeError. Nine assertion families,
foreign-error rejection and active private listener delivery produce eleven
separate deliberate failures. These are retained outside the original WPT rows.
All nine live assertion mutations are exercised in both policies with hit count
one. Changed VM execution, dispatch, fake Window labels and a replaced public
constructor are rejected. Setup errors, reentry and failed cleanup are controls.

Load is a synthetic **untrusted** runtime Event after scripts. Parser timing,
trusted browser loading, navigation, cross-realm callbacks and general Window
fidelity are not established. The route and all pass/failure consumer results
remain provisional. The default distinct VirtualWindow is unchanged and retains
its broader constructor/realm limits. Existing public listener state is not
claimed to be generally hardened. Global lexical declarations cannot be undone;
closing never permits reuse. Irreversible author changes cause an explicit
cleanup error after private Window authority is revoked.

`records.json.gz` contains four clean-source executions, eight original WPT rows,
44 separate guard rows and four actual mode receipts. `controls.json.gz` retains
30 real worker runs: four healthy, eighteen assertion mutations, eight provider
or label mutations. `source-files.json.gz` retains 469 source files;
`wpt-files.json.gz` retains the four original upstream resources. No full WPT
battery or new Chrome process was run for this packet. The two Chrome rows are
verbatim extracts from the unchanged, separately verified bc12 archive.

The final required normal hook reports 2,434 tests, 2,431 pass, zero failures,
one skip and two existing TODOs; 100% lines/functions and 97.38% branches. The
full local harness reports 874 tests, 592 pass, zero failures, 282 explicit skips.
Live original/negative controls and lifecycle controls have no skips. Earlier
failed gates are retained: the isolated parser prerequisite was missing, marker
line pointers moved, and a global-write control was needed. The first harness
run also found a forbidden direct Node import (corrected to the trusted factory
wrapper), plus one unchanged XML provenance negative timed out. Its bounded
replay passed in 350 ms, and the final full harness passed without a budget or
assertion change. No skipped native controls are claimed as run.

No new native build was made. The approved frozen parser/CSS addons and reviewed
optional Promise host payload are reused by hash. All full Rust source changes
since that frozen build are listed in the manifest; parser/CSS entry sources are
unchanged. This is not a current full native build or Rust certification claim.
The Promise payload is a normal-hook prerequisite, not Observable proof here.

Run `node verify.mjs --source /path/to/this/checkout` to check bytes and semantics.
The byte-only verifier needs no binaries, WPT checkout or Git history. Replay in
a fresh process with `node replay.mjs REPO WPT_ROOT NEW_OUTPUT_DIRECTORY`; it
requires the saved exact local addon prerequisites and a clean source checkout.
