# npm authored VM topology proof

Source: `6191dec1a` + `2b6cc19df` + `1a361bc84`, based on release `89f69a83d`.
Only the final v3 receipt is accepted. Earlier v1/v2 receipts remain held.
This is a bounded host audit, not a full 401 execution, complete host parity,
independent execution attestation, package freshness or foreign ABI certification.

The static inventory records all frozen 401 npm routes and resource preflight for
236 authored node/collection/traversal/classic routes. It executes no WPT script.
The 197 formerly receipt-less authored sources now require exact source pins and a
measured topology receipt before the first script. Pass and fail observations stay
provisional and excluded from ordinary parity totals. Previous source-specific
proofs remain required; no prior specialized host guard is replaced.

The producer checks the private runtime Window brand and canonical runtime Node
constructor. It compares opaque VM document/defaultView/Node references with the
real environment. Script `this` anchors the actual global, with separate window
and globalThis identity checks. Self-consistent fake document shapes and matching
fake global aliases reject. A genuine Event.target getter must accept a real Event
and reject a foreign receiver. Its TypeError and the VM's engine-created TypeError
anchor intrinsic prototype, constructor and native-function identity without
constructor aliases or replaceable instanceof behavior. Joint foreign aliases,
proxy/script constructors, deleted constructors/getters and foreign private-brand
getters reject. Shared helper SHA is
`db1873abec9cb1ea3677881555dfa2d179576bdaf5d0789ed51c96d3a22258e7`.

Both mode logs record six actual Node tests passed with zero skips. Eight original
WPT files retain exactly the same result arrays and completion as the old
`89f69a83d` controller using the same real runtime: 32 rows and five genuine FAILs
in each mode. Result hashes remain in the logs. Two real npm method faults turn
previously passing authored rows into failures. Fake property/lexical documents,
wrong globals, missing Node bindings, source drift and error aliases reject.
WPT sources, helpers, setup, assertions and expected results are unchanged.
The one-time receipt does not prove later mutations, all assertion callbacks,
parser timing, encoding, full Window behavior or browser error-realm equivalence.

The classic refinement log retains 23 registered source comparisons (22 selected
in the frozen 401). Four actual method faults now require named PASS-to-FAIL
transitions: contains 73, compareDocumentPosition 1406, NodeIterator 165 and
TreeWalker firstChild 51. The prior nextNode-only TreeWalker fault was too weak
because its affected row already failed; the stronger control replaces it.
The original WPT failures remain intact.

The consumer log records 268 tests, 261 pass, zero fail and seven explicit
integration skips. Those skips are not counted as execution. The initial normal
hook had zero failed tests but failed coverage due to the absent optional native
Promise payload; its held log is retained. The approved receipt-backed Mac payload
was copied only into this isolated worktree. Its C++ source hash matches this tree.
The 27 native prerequisite checks pass with zero skips. No default feature is
enabled, and no foreign target/ABI/CI claim follows from this local prerequisite.

Final normal hook: `TURBO_DOM_PROMISE_HOST_REQUIRED=1 git commit ...`, with unchanged
floors. 2305 total, 2302 pass, zero fail, one skip, two pre-existing TODOs; 100%
lines/functions and 97.43% branches. No native build or full WPT battery was run.
Raw stock archives and scores are unchanged.

Replay from the final source commit with the pinned WPT checkout and the real
receipt-backed native prerequisite available:

```sh
TURBO_DOM_PROMISE_HOST_REQUIRED=1 TURBO_DOM_WPT_CONFORMANCE=chrome-158 WPT_ROOT=/path/to/wpt node --test harness/dom-wpt/npm-authored-host.test.mjs
TURBO_DOM_PROMISE_HOST_REQUIRED=1 TURBO_DOM_WPT_CONFORMANCE=spec WPT_ROOT=/path/to/wpt node --test harness/dom-wpt/npm-authored-host.test.mjs
node harness/dom-wpt/npm-node-host-audit.mjs /path/to/wpt docs/evidence/dom-conformance-v0.8.11/npm-authored-vm-topology-1a361bc84/frozen-selection.json
node docs/evidence/dom-conformance-v0.8.11/npm-authored-vm-topology-1a361bc84/verify.mjs
```
