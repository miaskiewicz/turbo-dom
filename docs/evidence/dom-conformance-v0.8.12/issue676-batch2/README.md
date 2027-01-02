# #676 current-source triage: next ten original variants

Source45e15c966e821ce690daeb9086f4460920e2a2b5 adds only the preceding metadata
packet to afd5deb15; runtime bytes are unchanged. No production edit, native
build, original assertion change, issue edit or new DOM expansion credit.
These are ten more already-shipped frozen401variants, not a full401run.
The original revision, official manifest/resource hashes, worker dispatch,
per-file budgets, mode/host/delivery guards, exact current Node26.11/ABI147,
qualified addon inputs and pinned Chrome158 controls remain explicit.

| Original variant | Fresh Chrome IDs |
|---|---:|
| dom/ranges/Range-compareBoundaryPoints.html | 9313 |
| dom/ranges/Range-comparePoint.html | 5580 |
| dom/nodes/Node-replaceChild.html | 29 |
| dom/nodes/ParentNode-prepend.html | 22 |
| dom/events/Event-subclasses-constructors.html | 49 |
| dom/events/AddEventListenerOptions-signal.any.js | 11 |
| dom/observable/tentative/observable-every.any.js | 10 |
| dom/nodes/MutationObserver-transient-registered-observers.window.js | 17 |
| dom/collections/HTMLCollection-as-prototype.html | 2 |
| dom/nodes/Document-getElementsByTagNameNS.html | 14 |

Fresh Chrome has15047rows:15046PASS and one rawFAIL. All ordered names match
historical Chrome exactly. Native npm Chrome mode matches every current Chrome
name/status, including that same rawFAIL. Native npm strict has15047PASS.
The existing `htmlcollection-inherited-name-write` profile decision accounts
for the strict PASS versus Chrome FAIL. Do not turn the strict PASS into a bug,
XPASS against an invented expected failure, or a rewritten Chrome expectation.
The original shared failing row is retained verbatim:

> HTMLCollection as a prototype and setting own properties

Its Chrome message expects string `foo` but gets the element named `named`.
Every other native row matches. Completed child processes, completion callbacks,
original resource bytes and trusted conformance/host evidence remain intact.

## WASM results and actual availability limit

Nine original files complete per WASM profile with15037rows. Chrome mode has
15036PASS plus the same one raw collection FAIL; strict has15037PASS. Those
nine files retain all exact fresh Chrome names. The tenth file,
Observable-every, is honestly **unsupported**, with reason `Observable runtime
provider unavailable`, zero executed rows, in both modes. Its ten historical
IDs are not discarded from the inventory or counted as passed. There are no
new raw algorithm failures, incomplete worker timeouts or hidden load errors.

A fresh direct runtime control confirms the default WASM environment has
Observable undefined, optionalNativeHostAllowed=false, and zero native addons
loaded. This is the existing portable default policy. Explicit
`createEnvironment(...,{observable:true})` works under the same WASM parser on
the qualified Node26 host, loading the genuine native-promise addon. This proves
a possible explicitly qualified host lane, not default portable Observable
parity. No harness flag, fake interface or runtime policy changed in this batch.
The original unsupported reports remain authoritative for the tested defaults.

## Separate explicitly qualified Observable lane

The default WASM unsupported/zero-row reports above remain unchanged. A separate
opt-in lane uses the public `observable:true` option under the same real WASM
parser. It passes the same original ten Observable-every rows in each profile,
with exact fresh Chrome names/statuses and all existing assertion, error-report,
task-order, mode, resource and inventory guards. This is labeled
**WASM parser + qualified native Promise**, not portable JavaScript or the
default WASM environment. These two duplicate-mode reports add no new variant
or expansion credit and do not replace either original unsupported report.

Each child measures actual parser mode=wasm and binding identity with the real
WASM package, and exactly one loaded native module: the genuine Promise addon,
SHA2560588fa358e552c98bdc4bd1f49f95fc32a5d4169b29b663894a2839953a0b25e,
on Node26.11.0/ABI147/DarwinARM64. The external runner rejects qualification if
any other native addon appears. The original worker remains byte-exact at
SHA256e747a8c657fccca57757533ba3990fb244db672c103b7165bab9d556b6fa93b8.
A separate untracked test-only worker copy, SHA2564bbde88220508fd6021b67b0ec3b9af63191d5b6982d62dad36bd57d09cc54be,
adds only the explicit option, narrow source/platform/addon guards and report-only
host measurements. All original WPT source/assertion/error/clock guards stay
unchanged. Real wrong-parser and wrong-source inputs are rejected. No runtime
default, broad401approval flag, source assertion or shipping worker changed.

## Classification and retained scope

All50reports and raw stdout/stderr are retained. The16original resource/helper
files were fetched only at the frozen revision and matched immutable401hashes.
The evidence wrapper uses actual official-manifest/cohort approvals and the
unchanged guarded worker/exported reporting paths; no support flags or constants
were invented. Its source/input/Node/addon hashes and before/after guards are
stored. Host classes remain preparsed-document, node-main/distinct Window,
split-Window/VM, native Observable and collection realms as each worker reports;
matching rows are not a certification of unrelated realm/parser-time behavior.

#683 remains the separate user-approved native Node compatibility deferral.
Its exact ancestry IDL row is outside the frozen401file inventory, so it was
not synthetically added here. The first two triage batches now recheck/classify
16of401variants on current npm/Chrome;385remain. #676 is open. No broad401
launch, production patch, shipping claim or expansion credit follows.
