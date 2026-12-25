# PI order, escaped scalar parsing and exact UTF-16 limits

This candidate addresses #677, #678 and #679. Final commit-gate and release-merge
receipts follow separately. This file does not claim a release or publication.

## Order

An ordinary 262,144-attribute PI exhausted the former fixed probe quota and
silently returned source order, unlike pinned Chrome158. Both runtimes now
retain the same insertion/growth/rehash order without that fallback. The full
65,536 / 131,072 / 262,144 name inventories and clone controls are archived;
summary SHA256s cover every name, not just samples. Native unit and public V8
controls match all six full-order hashes. npm public controls additionally
verify data reassignment; strict mode keeps source order. Existing mixed-width,
collision, growth and mutation controls still pass.

The fixed quota is replaced by an explicit input-dependent bound, **not** a
claim of unchanged fixed work or linear worst-case behavior. Triangular probing
visits every slot in a power-of-two table; private tables remain at most half
full. The proof in `docs/dom-conformance/pi-order-bounds.md` gives at most 12n²
bucket probes and O(n+L) live storage, with separate hashing costs. Collision and
permutation units exercise the bound. No unreachable-branch exclusion was added.

## Escaped scalar parsing

The rare sentinel path now emits the same runtime columns directly from the
PI tokenizer tree. It avoids the intermediate native Tree/XmlResult/second
flattening. Literal sentinel escaping and numeric-reference escaping retain
distinct tokenizer roles; decoding happens after private PI markers are consumed.
Units cover attributes, names, comments resembling PI markers, raw script text,
templates and doctype identifiers. The ordinary fast path stays separate.

The saved prior-batch addon and current ordinary native addon were compared in
ABBABAAB order. Each position/case used a fresh Node process; module loading and
input creation were outside clocks. Cold means the first parse in that process,
not OS cache eviction. Warm means 15 parses after five primes and GC. There are
32 independent process rows, with four observations per variant/case. Every
output digest matches. The process was kept awake and Surf held CPU work.

| Input, 20,000 cells | Cold time change | Warm time change | Peak process RSS change |
| --- | ---: | ---: | ---: |
| Ordinary | +3.3% | +1.8% | +0.3% |
| Numeric sentinel reference | -88.4% | -89.0% | -67.7% |
| Literal sentinel / comment collision | -95.7% | -96.0% | -79.1% |
| Templates with sentinel text | -83.7% | -84.4% | -75.5% |

These are direct-parser microbench results, not whole Vitest or app speedups.
RSS is the whole measured child process before output digesting, not Rust-only
allocation or per-call live memory. The ordinary case is near flat; no ordinary
speedup is claimed. Raw wall/CPU/resource rows, exact artifact/driver hashes,
fixture construction and output hashes are retained with the benchmark driver.

## Exact UTF-16

Malformed input now uses the exact typed bridge through an explicit limit of
8,388,608 source UTF-16 units. Larger malformed input fails with RangeError
before parsing and before replacing live nodes. It never silently repairs
surrogates by falling back to the scalar bridge. The existing 16,777,216-word
result budget and one-million-node wire limit remain. Unlimited input is not
claimed; this bound can still use substantial memory.

Pinned Chrome controls cover just below/at/above the old 1Mi-unit boundary,
2Mi units, and the accepted 8Mi-unit edge. Native, WASM and the actual combined
native addon all match. Both runtime profiles pass the 20-case document/fragment
matrix. Extra controls mix valid pairs and lone units, template contents, reset,
retained old nodes, oversized atomic rejection and recovery to ordinary input.
Combined native CSS startup retains its genuine combined-parser selection.

Fresh WASM bootstrap formerly read a replaced host text-codec getter before the
typed guard. The guard now runs before loading; tests prove zero getter calls
and a safe retry. Word-array prototype/method/species changes fail closed.
Provider selection can itself reenter and change an intrinsic; a separate
post-selection check rejects it before the exact parser runs. No injected
provider receives native parser provenance from its shape.

## WPT and validation scope

Three original DOM-Parsing WPT sources add eight assertions. Pinned Chrome and
Rust/npm adapters pass all eight in both profiles, without expected failures or
ignored cases. The original `innerHTML = null` assertion exposed an old npm gap;
the fix retains undefined conversion and detached-child identity. Source pins,
offline original-byte archive and replay instructions are in the html-pi suite.
These cases are not counted in the later DOM-only 200-case task.

Full root parser units passed 41/41; scoped native PI units passed 13/13. Normal
NAPI, WASM and combined native builds passed. Strict core/parser Clippy and
complexity checks passed. LLVM nightly real branch instrumentation measures
22/22 changed executable Rust lines and 6/6 changed mapped branch arms covered
by units. This is an exact changed-code scope, not full-crate or MC/DC coverage.
Node/V8 unit coverage measures 50/50 changed mapped JS lines and 34/34 changed
mapped branches. A real provider-selection reentry test covers the defensive
post-load guard. The normal npm commit gate is recorded on final acceptance;
no unmeasured percentage is inferred from descriptors or test counts.

Final acceptance: feature79920b8e8 passed the normal npm commit hook with2803
passes,0failures,7existing optional skips and2existingTODOs. Full runtime
coverage is100% lines/functions and97.50% branches. Release mergeaffcfc686e
contains the tested source. See ACCEPTANCE.json and compressed gate log.
