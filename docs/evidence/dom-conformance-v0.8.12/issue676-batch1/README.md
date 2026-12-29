# #676 current-source triage: first six variants

Source `afd5deb1573e6bc94981f009884f140c3cbfe4d0`, clean before/after.
No runtime source changed. No Cargo or native rebuild. This is **6 of the frozen
401 variants**, not a full401 run or completion of #676. Zero new DOM expansion
credit: all six original sources were already shipped in the release inventory.

The original WPT revision is e4262470e942d456c363f674c6b5eec749845aca. The11
source/helper files match both the immutable401resource map and the historical
Chrome report hashes. Independent current Chrome158.0.8127.88, executable
SHA25661c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97,
is authoritative. Every fresh ordered name matches its historical name here;
no names, statuses, exceptions or assertions were filtered or changed.

| Original variant | Current Chrome IDs | npm native Chrome/spec | npm WASM Chrome/spec |
|---|---:|---|---|
| dom/nodes/Node-textContent.html | 81 | 81PASS / 81PASS | 81PASS / 81PASS |
| dom/nodes/Node-insertBefore.html | 40 | 40PASS / 40PASS | 40PASS / 40PASS |
| dom/nodes/Node-isSameNode.html | 9 | 9PASS / 9PASS | 9PASS / 9PASS |
| dom/ranges/StaticRange-constructor.html | 17 | 17PASS / 17PASS | 17PASS / 17PASS |
| dom/traversal/TreeWalker.html | 761 | 761PASS / 761PASS | 761PASS / 761PASS |
| dom/nodes/Node-compareDocumentPosition.html | 1444 | 1444PASS / 1444PASS | 1444PASS / 1444PASS |

Each of the five configurations has2352PASS,0rawFAIL and exact name/status parity.
All30fresh reports complete with status zero and child exit zero. The12native
and12WASM npm reports have valid trusted strict/Chrome mode traces. The fresh
Chrome source/resource/assertion-delivery guard passes for each original file.
No XFAIL or XPASS was manufactured: these six have no current raw failing rows.
All stdout, stderr, callbacks, execution traces and guard results are retained.

## Host limits stay visible

The existing routes and their source/resource guards were used unchanged.
Node-textContent, TreeWalker and Node-compareDocumentPosition retain the
preparsed-classic-document classification. Node-insertBefore retains
node-main-realm-node-scripts, Node-isSameNode retains npm-authored-split-vm-topology,
and StaticRange retains node-main-realm-distinct-window. Passing these fixtures
is not proof of arbitrary Window/realm equivalence or parser-time behavior.

The available shared WPT resource root was partial, not a full upstream Git
checkout. No fake Git revision was installed. An evidence-only wrapper verifies
the checked-in official manifest hash, parses it with the unchanged official
parser, obtains actual approvals from the existing cohorts, then calls the
unchanged dispatch, runWorker, workerBudget, workerRequiresResources and
prepareBatteryReport functions. The11original files were fetched at the exact
revision and required the frozen resource hashes before any child ran. Existing
fixture and helper guards execute inside the actual workers too.

Each run records the current Node26.11.0 executable hash, V8/ABI147, all native
addon hashes, all runtime/harness source hashes, and the exact driver/resource
inputs. Native assets are the set qualified by the preceding normal hook; this
is not a new native-build provenance claim. For WASM, an independent unchanged
runtime load confirms mode=wasm and binding identity with the actual pkgmodule,
with zero native addons loaded. The parser glue and wasm payload hashes remain
unchanged after the12WASM workers. The optional native collection backend is not
silently forced into portable runs.

## Historical gaps versus current evidence

The old7c1e278 snapshot has198 variants with raw status/name differences from
its Chrome run. Those are historical triage candidates, not198current product
bugs. It recorded missing VM Node constants and undefined/NaN expectations,
missing StaticRange/isSameNode exposure, and a Node-textContent harness error.
Those six files now match current Chrome without new runtime work. Eight narrow
existing direct unit tests also pass, but those tests do not replace the
original WPT evidence.

The remainder of the401selection still needs current-source recheck and
classification. A proposed next ten-file batch preserves15047historical names
and resource hashes for Range coercion/order, mutation, events, AbortSignal
listener options, Observable, MutationObserver, collections and namespaces.
It is not executed by this receipt. HTMLCollection-as-prototype had one raw
Chrome failure historically; any current shared failure must remain visible.
The #683 ancestry IDL row is outside the frozen401file inventory and stays in
its separate user-approved Node-compatibility deferral. It is not invented as a
new row in this battery. #676 remains open; no issue state was changed.
