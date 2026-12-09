# v0.8.10 browser parity backfill audit

The backfill starts at `8b289ba3`. Its first patch is `7873428e`.
This audit records source-bound checkpoints, not live release status. Later
consumer and CI results are in [the release notes](RELEASE-v0.8.10.md); the
[performance follow-up receipt](evidence/v0.8.10-perf-work-reduction.json) covers
the changed lines and branches after the older whole-PR coverage checkpoint.
Two further adversarial review passes and a documentation sweep use frozen branded
Chrome **158.0.8127.108**, V8 **15.8.62.84**, against the real Rust/V8 binding
(V8 **15.8.62.31-rusty**). Probe controls record source and executable hashes.
These are bounded behavior and shape checks, not complete browser conformance.

## Review one: incremental HTML and ownership

Issues #626–#631 cover captured WritableStream use, script-element rejection,
custom-element construction before child tokens, template-content ownership,
adoption-agency node moves, and fixed insertion anchors. Tests include nested
and malformed templates, foster parenting, guest text edits/removal, iframe
adoption, mutation records, inert custom elements, connection reentry, native
storage collection, retired owners and execution termination.

## Review two: conversion, brands and retained state

Issues #632–#635 and #638 cover genuine typed-array brands (foreign realms and altered
prototypes), callable URLSearchParams records/pairs, entry conversion order,
iterable observer thresholds, float storage, BigInt rejection and empty threshold
lists. Closed, aborted, abandoned and rejected streams release parser records.
Opaque private IDs replace the registry's linear token scan. Closed sanitizer
unwrap/drop entries are pruned from parser roots; a 128-chunk regression keeps
root pins bounded while preserving all inserted nodes.

## Sweep of turbo-surf v0.8.9 documentation

Main `c87227dc` contains old Chrome-155 API tables. The actual newer 75-interface
Chrome-158 inventory is preserved at turbo-surf `87d5082e`,
`harness/detection/API-INVENTORY.json`: **42 missing own members / 65 paths**.
The following accounts for every listed path without treating ownership or
prototype order as proof of full behavior:

| Inventory paths | Outcome |
| --- | --- |
| 22 Element, 10 ShadowRoot, 9 canvas missing members | Opt-in profile #618 plus incremental-streaming backfill; committed member shape/behavior controls. Canvas rendering capabilities still depend on the embedder. |
| Document.oninstallresult | #636: getter/setter shape and cancellation/dispatch regression. |
| DocumentFragment.querySelector native source | #636: public native function source and original native behavior. |
| Four prototype member-set summaries | The missing members above are supplied by the opt-in profile. A fresh complete surf capture is still required after integration. |
| Eight prototype-order paths | #637: live Chrome controls for Document, Element, HTMLElement, HTMLCanvasElement, Navigator, both ReadableStream readers and ShadowRoot. Relative order is tested on all five supplied DOM interfaces; Navigator/readers are embedder-owned and use the expanded table when deferred key ordering finishes. |
| Ten captureStream / transferControlToOffscreen function paths | Surf-owned `rust/crates/turbo-surf-render/src/canvas_media_stubs.js`; not repaired by changing the DOM binding. Existing surf #28 retains the residual inventory. |

Chrome's Navigator member set varies between opaque/insecure documents and
localhost. `key_order_chrome158.json` preserves all three captures and explicitly
selects localhost. No realm difference is silently normalized away.

The current CSS identity known-gap rule is stale for its twenty tested inputs:
all twenty real engine grammar answers now equal Chrome 158. The saved
[probe](evidence/v0.8.10-css-identity-probe.js) and
[paired results](evidence/v0.8.10-css-identity.json) retain the measurement.
This does not certify full CSS grammar, layout, or a fresh surf-wide identity run.
Historical audio, transport, resource, scheduler, security and layout residuals
in surf's long checklist are not closed by this DOM audit.

## Reproduce

Supply the hash-verified V8 SDK environment used for normal browser-env builds.

```sh
mkdir -p .evidence/parity-audit
CARGO_TARGET_DIR=/path/to/cache scripts/parity-coverage.sh 8b289ba3 .evidence/parity-audit
cargo test -p turbo-dom -p turbo-dom-browser-env --lib
cargo clippy -p turbo-dom -p turbo-dom-browser-env --lib --example parity_probe -- -D warnings
node crates/turbo-dom-browser-env/scripts/chrome158-surface-chrome-control.mjs \
  --chrome /path/to/frozen/Chrome \
  --probe "$PWD/crates/turbo-dom-browser-env/src/parity_backfill_probe.js" \
  --out .evidence/parity-audit/backfill-chrome158.json
cargo run -p turbo-dom-browser-env --example parity_probe -- \
  crates/turbo-dom-browser-env/src/parity_backfill_probe.js
```

The diagnostic example supplies a small WritableStream sink scheduler, DOMMatrix
stand-in and an engine-backed CSS namespace. DOM nodes, parsers, ownership and
lifecycle hooks remain native. It is not a Web Streams or raster conformance run.
The earlier backfill receipts combine Istanbul and LLVM branch data since their
stated task base. The final whole-PR receipt below instead uses the PR merge base.
Test files, the stated inline test tails and test-only instrumentation are excluded.

First review-batch changed-branch gate: **223/223 (100%)**, with
[source hashes and validation receipt](evidence/v0.8.10-backfill-branches.json).
The full library run passed 396 core and 1,108 browser-env tests (14 existing
ignores). Final parser-root and profile-order additions pass the focused gate.
Strict library/example Clippy, version sync and copied-source checks pass.

## Deep Window follow-up

The [saved crawler and runbook](WINDOW-CRAWL.md) extend the named-interface audit
through nested descriptors, symbols, prototypes and getter-returned objects, with
explicit cycle references, budgets and inspection failures. Sixteen tool tests
cover cycles, nested function comparisons, symbols, getter policies/errors,
truncation, reference IDs, descriptor traps and the generated-probe/diff CLI.

DOM issues #639, #641, #642 and #643 have test-first Chrome controls: non-enumerable
URLSearchParams iteration, CDATASection/Text and SVGSVGElement/SVGGraphicsElement
inheritance, Path2D native non-constructor methods, canvas readback arity, exact
nested unscopables, all twelve CharacterData positional HTML methods, and live
table row/cell collections and mutators. Table tests also cover setter relocation,
index-conversion reentry, adoption, foreign nodes, span limits, reflection and
page-patched intrinsics. No table geometry is fabricated. XML tests cover parsed
HTML/SVG/MathML script namespaces and qualified attributes, HTML/XML/XHTML document
kinds, real UTF-16 import and streaming, while explicit namespace creation stays
intact.

The final changed-production-branch gate for this follow-up is **402/402 (100%)**
since `8b289ba3`, with a [source-hashed receipt](evidence/v0.8.10-window-backfill-branches.json).
The final gate passes 22 core stream tests and 38 Chrome/profile tests, plus the
platform globals, observer, sanitizer, XML/document and collection cohorts. The
full library run before the final XML-only additions passed 397 core and 1,114
browser-env tests (14 existing ignores); the final XML additions pass the focused
gate. Strict library/example Clippy, crawler tests, version sync and copied-source
checks pass. Full browser runtime integration and canvas media residuals are
tracked in surf v0.9.0 #632/#633; bare-binding differences are not automatically
classified as production surf defects.

## Post-push graph scan and HTML content follow-up

A fresh paired deep crawl after push `a186b5a7` reached 11,901 Chrome objects
and 5,517 native objects. It compared 5,505 object pairs and saved 4,437 raw
difference paths / 248 unmeasured paths. These counts include prototype cascades,
host APIs and diagnostic stand-ins; they are not independent defect totals.
No graph budget was exhausted. Chrome listed 27 deprecated `epub*` style keys
without descriptors, so its graph explicitly has `complete=false`; the native
graph has `complete=true`. The [scan receipt](evidence/v0.8.10-window-postpush-scan.json)
retains policy, counts, limits and raw artifact hashes.

DOM issue #644 repairs 24 content members found in that scan: legacy HR/list and
other HTML reflections, signed numeric conversions, direct child title text
(including CDATA), and the live `map.areas` HTMLCollection. Tests cover defaults,
borrowed brands, setter arity, conversion failures, signed zero, integer limits,
nested versus direct title text, collection identity, namespaces, renaming and
cross-document adoption. Review also adds unsigned-reflection BigInt regressions.
Input dimensions depend on type/layout and belong in the matched full-runtime
measurement under surf #633; they are not filled with a plain reflected value.

Two review passes of this follow-up found and covered separate edge cases. The
first catches signed-zero identity and the lenient numeric setter-without-argument
contract. The second catches BigInt accepted by the existing unsigned converter,
and checks title child-text semantics plus live collection namespace/adoption
behavior. The red logs and paired controls retain the failing cases before fixes.

Final HTML content follow-up gate: **441/441 changed production branches (100%)**
since `8b289ba3`, with [source hashes and cohort results](evidence/v0.8.10-html-content-branches.json).
All 39 Chrome/profile tests pass, including the BigInt and signed-zero controls.
This retains the stated task-base scope and does not certify the whole preexisting
release branch.

## Repeat crawl and profile order

The repeat after push `014abb7c` confirms all 24 HTML absences are gone and no
new difference paths appeared. The [repeat receipt](evidence/v0.8.10-window-repeat-scan.json)
records 4,413 remaining diagnostic paths and unchanged measurement limits.

Issue #645 covers eight preexisting DOM prototype-order paths and NodeFilter's
frozen constant insertion order. Its expanded, source-hashed
`key_order_deep_chrome158` control retains all three Chrome realms and covers 18
interfaces. The profile now merges base and overlay entries, so interfaces added
after Chrome 156 also get ordered. Tests first reproduced all nine order failures;
the expanded order check, nine default/deferred order tests and traversal
regression pass. Frozen NodeFilter values and descriptors stay intact.
Global Window order, Location and Worker remain full-host measurement under surf
#633; relative key-order checks do not certify every member's behavior.

Final profile-order gate: **443/443 changed production branches (100%)** since
`8b289ba3`, with [source hashes and cohort results](evidence/v0.8.10-key-order-branches.json).
All 39 Chrome/profile tests, nine default/deferred key-order tests and traversal
regressions pass. The hidden-shim test uses raw JS because Istanbul itself adds
`__coverage__`; LLVM Rust instrumentation stays enabled and Chrome cohorts still
supply JS coverage. Strict library/example Clippy also passes.

Post-push verification at `5bab74a4` resolves all nine DOM key-order paths with
zero newly introduced paths. Across the two follow-ups, 33 diagnostic paths are
resolved. The [final scan receipt](evidence/v0.8.10-window-final-scan.json) retains
raw hashes and limits: 4,404 remaining diagnostic paths / 248 unmeasured paths,
not a full-browser parity claim. Remaining own-key order differences are the
host Window, Location and Worker paths tracked by surf #633.

## Clean Fast API reads and final combined gate

Issue #616 is a Rust-only change to the five existing read callbacks. A native
predicate checks queued mutation/media work, active reactions, ownership/GC
state and radio-owner scans. Dirty or uncertain cases keep the original boundary;
CallbackScope, TryCatch and local document pins remain. Saved checked-radio
documents conservatively keep the full path. The predicate scans saved documents.
[Design and measured limits](../tools/parity/evidence/fast-api-clean-616.md) explain
why no new V8 patch, ABI or external reference is needed.

Matched old-fast/candidate-fast ABBA controls show 17.249% less elapsed time with
one document and 11.184% with 32 documents; all 14 pairs improve. Both binaries use
the same hot-loop source, SDK and opt-level-3/no-LTO profile. These are local
microbenchmarks, not application-wide speedups. The larger fast-enabled/disabled
gap is not attributed to this patch.

The final merged runtime gate passes **487/487 changed production branches (100%)**
since `8b289ba3`. The merged full browser library passes **1,192 tests, seven
ignored**, using LLVM-instrumented Rust and raw production JS. The isolated
normal-library run passes 1,191 tests before the additional main-branch legacy
content test. Both library/examples pass strict Clippy. The
[combined receipt](evidence/v0.8.10-combined-branches.json) hashes current merged
sources and records every cohort. This retains the task-base runtime scope;
it does not certify the entire preexisting release branch.

Issue #646 fixes a crawler blind spot: undetectable HTMLDDA values such as
`document.all` are real objects even though typeof reports undefined. The graph
now retains their object references, properties, cycles and an undetectable flag.
Nineteen Node tool tests pass, including the native V8 undetectable-object
fixture and selected-root capture. Earlier graph receipts retain the older probe
hash; fresh comparisons must use the same updated probe in both runtimes.

The #646 metadata regressions also keep function name/length inspection in own
data descriptors; getter-backed or nonstandard values stay in the property graph.
This avoids invoking metadata getters and keeps circular nonstandard names
serializable. The constructibility check uses a controlled proxy construct target,
which returns an object without reading the candidate's prototype or running its
body. Tests reproduce seven unintended getter calls and circular-JSON failure
before the fixes, then assert zero calls and a valid reference graph.

The final [release graph verification](evidence/v0.8.10-window-release-verification.json)
at `83ad0adc` uses the getter-safe, HTMLDDA-aware probe in both real runtimes.
Chrome and native captures both retain the undetectable `document.all` object
and its three indexed entries. There are no HTMLDDA mismatches and no newly
introduced diagnostic difference paths. Counts are 11,902 Chrome objects /
5,565 native objects, 4,404 raw paths and 248 unmeasured paths. No graph budget
was exhausted; Chrome's 27 CSS descriptor inspection failures remain explicit.


## Bounded release follow-up: December 9

The fresh depth-12 Window scan repeats the prior 4,404 raw path differences and
248 unmeasured paths, without budget cuts. Increasing depth alone finds no new
reachable graph; constructed-instance behavior still needs explicit probes.
The reusable [crawler](../scripts/window-crawl.mjs), its 19 regression tests and
[runbook](WINDOW-CRAWL.md) were already committed to release/0.8.10.

Issue [#649](https://github.com/miaskiewicz/turbo-dom/issues/649) fixes three
bounded contracts, using a new paired [probe](../crates/turbo-dom-browser-env/src/window_release_probe.js)
and [Chrome 158 control](../crates/turbo-dom-browser-env/src/window_release_chrome158.json).
The control agrees in three fresh Chrome realms and pins both executable and
probe hashes. The native regression fails before the fixes and passes afterward.
CSSNestedDeclarations.style and CSSImportRule.media now forward assignments;
CSSStyleRule.style forwards the original value without early conversion. Nested
declarations keep their style in private state, so the prototype setter is no
longer bypassed by an own field, and reject other CSSRule brands. Tests include
raw object/Symbol forwarding, overridden and readonly target properties, missing
values, native conversion errors and borrowed getters/setters.

UIEvent and InstallResultEvent constructors now inherit Event's static constants.
reportError rejects construction in V8 before reporting any value, while normal
calls still dispatch the error. CSSStyleRule.cssRules is now a readonly SameObject
prototype property rather than an own field.

Issue [#647](https://github.com/miaskiewicz/turbo-dom/issues/647) now supplies real
local length, point, bounds and fill/stroke geometry for seven SVG shapes.
Private SVGPoint/SVGRect values enforce brands and finite conversions. The
[geometry contract](SVG-GEOMETRY.md) records limits; text/group boxes, CTM and
remaining matrix/animated-length work moved to #650, v0.9.0.
Legacy event constructors, remaining CSS forwarding leads and ImageData instance
shape measurement are tracked in [#648](https://github.com/miaskiewicz/turbo-dom/issues/648),
also v0.9.0. Stand-ins in the bare-binding diagnostic remain separate from full
production turbo-surf measurements; existing turbo-surf #632/#633 cover that host
work. Raw path totals are not independent defect counts or a parity guarantee.

The geometry/window patch is pushed as `20ae3118`. Its production browser-env
library run passed 1,198 tests, with seven preexisting ignored tests. The changed
branch gate reached 236/236 for that wave and 723/723 for this task since
`8b289ba3`; these are local changed-branch certificates, not a claim about all
earlier release changes or the full CI platform matrix. Strict Clippy passed.

The [post-push depth-12 receipt](evidence/v0.8.10-window-post-geometry.json) records
11,902 Chrome objects / 5,578 native objects, 4,390 raw difference paths and
248 unmeasured paths. Neither runtime hit a graph budget. Chrome retains 27
explicit CSS descriptor inspection failures. All 69 newly named difference
paths belong to shared StorageEvent constructor ancestry: pair deduplication
shifted the existing legacy event gap after UIEvent was corrected. This remains
within #648. Constructed geometry behavior is measured by its separate probe.

## Post-push ownership review (#651)

The payroll consumer isolated a new release stall to a final dialog-removal wait.
The same focused test passes on v0.8.9; native samples on `20ae3118` spend most
time in ownership reconciliation. Live inspection found advancing iteration over
millions of historical wrapper IDs, not evidence of a persistent parent cycle.

Commit `71a398a9` prunes proven-collected weak wrapper cache entries once per new
GC, marks their owner dirty and compacts sparse cache/graph tables. Root walks
use live ownership-graph membership, preserving independently pruned cache
entries whose graph wrappers are still held. V8 component-leave operations still
run for retired placements. No arbitrary walk budget bypasses reconciliation.

The new regression failed with 16,488 visits for eight live wrappers before the
fix. The fix passes 50 ownership/GC/storage tests, including descendant-held
ancestor/sibling identity and large collected graph storage. Strict Clippy and
the copied-source guard pass. The [updated branch receipt](evidence/v0.8.10-ownership-branches.json)
records 739/739 changed runtime branches since `8b289ba3`. The full `71a398a9`
browser library passes 1,200 tests with seven preexisting ignores. The rebuilt
payroll consumer still looped on that cache-only head. The separate CSSOM
mutation defect was tracked in #653; later combined frame/metric validation is
recorded below. This cache fix alone did not establish that the payroll wait or
the older unrecorded animation crash was fixed.

## Second post-push review: CSSOM no-op mutations (#653)

Bounded consumer traces isolate repeated MUI TextareaAutosize writes of an
unchanged hidden textarea width. A new [paired probe](../crates/turbo-dom-browser-env/src/css_noop_mutations_probe.js)
and [Chrome 158 control](../crates/turbo-dom-browser-env/src/css_noop_mutations_chrome158.json)
reproduce the contract independently of React: the old binding delivers eight
observer callbacks before the probe safety stop; Chrome delivers once.

Declaration writes now compare parsed values and priority before committing the
style attribute. Equivalent shorthand expansion, custom values and pending
substitution text preserve the old declaration. Equal serialized text alone is
insufficient: Chrome still emits for `1.0000001px` to `1px`, but not for
`1.00000001px` to `1px`. Native parsed-value equality preserves that distinction.
Readonly checks and conversion still run. Explicit cssText and setAttribute
assignments continue to emit records, even for equal strings.

## Numeric metrics, frame pacing and traversal callbacks

Issue #654 adds numeric, readonly CSSOM View metrics to the bare no-layout binding
and paces its fallback animation frames at 16 ms. These configurable metrics are
zero in the bare binding; turbo-surf supplies real layout getters. The fallback
checks callback callability synchronously, preserves the window receiver, and
uses a captured clock. Chrome controls cover detached metrics, brands and
descriptors; fake-clock tests cover frame pacing, cancellation and host overrides.
The full browser-env library passes 1,205 tests with seven existing ignores.

All five original turbo-test consumer suites pass on producer `a2e18dde` plus
the reviewed runner frame adapter: 92,050 passed, zero failed, six existing skips.
This validates the recorded payroll stall, not the older unrecorded animation crash.

The [post-metrics deep scan](evidence/v0.8.10-window-post-metrics.json) compares
5,573 object pairs and records 4,384 raw difference paths / 230 unmeasured paths.
No graph budget was exhausted. Host APIs and inherited cascades remain in those
counts; the scan is not a production turbo-surf parity certificate.

Issue #655 follows the scan with 1,848 TreeWalker matrices, 96 NodeIterator
sequences and six callback cases against three agreeing Chrome 158 realms.
The callback cases expose strict function receivers, reentry during return-value
conversion, and callable HTMLDDA filters. The saved probe and control are
`dom_traversal_deep_probe.js` and `dom_traversal_deep_chrome158.json`.

At the pre-performance follow-up checkpoint, the whole-PR changed-production-branch
gate passed **1,843/1,843 (100%)**
against `39ff39345642ea84a18ca764f006aa78427f073b`. The
[source-hashed whole-PR receipt](evidence/v0.8.10-whole-pr-branches.json) supersedes
the narrower backfill receipts for this requirement. Final consumer repin remains
separate from this local gate.

The whole-PR public edge probe records three larger remaining groups in
[v0.9.0 #656](https://github.com/miaskiewicz/turbo-dom/issues/656): saturated
IntersectionObserver numeric margins, CSSCounterStyleRule descriptor validity,
and genuine CanvasImageSource brands. Six exact divergence assertions preserve
the current differences; these rows are not claimed as browser parity.

Local CI replay also found stale format, probe-approval and parser-fixture checks.
A fresh Chrome 158.0.8127.108 capture agrees with all 200 document cases, 833
selector cases and 14 probes in the current core fixture. Both fixture copies and
their source/control hashes now agree. All 17 local guard commands pass. Rust
and JS complexity checks use CI's exact pinned tools and unchanged limits.

## Whole-PR gate and local validation

The whole-PR gate includes older release work, the native browser environment,
parser/layout code and the changed npm runtime branches. LLVM can emit several
copies of one branch for generic or feature instantiations; the checker unions
counts by filename, source span and branch kind. Three controls prove a cold copy
cannot erase a covered outcome or turn an unseen outcome into a hit.

All 202 core/parser/layout test binaries pass. Current browser-library case
validation totals 1,214 passed and seven existing ignores across the full run
and focused follow-ups. The full run first found one stale fixture hash/count;
the refreshed 200-case Chrome control and corrected adapter check pass. The
receipt preserves that history rather than claiming a second clean full run.
All 1,566 npm tests pass on the rebuilt addon; changed Node branches are 105/105.
The existing global runtime branch floor stays 97.3% (measured 97.34%).

Seventeen local CI guards, nine core/parser/layout Clippy feature configurations,
browser-env Clippy over all targets with host-internals/test-support, exact-pinned
complexity checks and 22 crawler/source-union tool tests pass. No remote CI run
is required for these local results. Other operating systems and a production
surf-wide recapture are not certified by this macOS run.

The opt-in Rust coverage wrapper includes owned core/parser/layout libraries so
integration tests count their branches. Ordinary builds and SDK/dependency
artifacts do not use that wrapper. The whole-PR run adds all workspace test
binaries to the native browser cohorts in `scripts/parity-coverage.sh`, merges
their LLVM profiles/objects, and merges final Node V8 coverage converted with
v8-to-istanbul before `scripts/parity-branch-coverage.mjs check`.

Private helper seams are injected only in the explicit cfg(test) unit install.
They exercise guarded malformed records and host-accessor failures. The JSON
result allocation test injects None; it does not exhaust V8 memory. These tests
and the six #656 known-gap assertions are not additional Chrome-parity claims.

The strict bootstrap unit exposed #657: a setup probe was cleared, then passed
to the native projector at the end of bootstrap. Removing that stale call makes
the strict install reach completion without the swallowed TypeError. Traversal
#655 and this fix retain their red/green logs in persistent local evidence.

## Final post-push reviews and graph scan

Two successive [post-push self-review rounds](evidence/v0.8.10-postpush-reviews.json)
cover callback/ownership boundaries and parser/codec/resource assumptions. They
are not independent external reviews. No further release regression was found.
A bounded constructor probe does expose four preexisting Path2D brand/coercion
gaps, recorded with [paired Chrome/native results](evidence/v0.8.10-path2d-constructor-gaps.json)
and [saved source](evidence/v0.8.10-path2d-constructor-probe.js). The wider genuine
brand/cross-realm constructor family is tracked for v0.9.0 in
[#658](https://github.com/miaskiewicz/turbo-dom/issues/658).

The [final deep Window scan](evidence/v0.8.10-window-final-scan.json) on pushed
runtime `e9c43259` again compares 5,573 pairs: 4,384 raw difference paths and
230 unmeasured paths. Compared with the post-metrics scan, zero paths were added
or removed. Neither graph exhausted a budget. Chrome's 27 CSS descriptor
inspection errors remain explicit. This is metadata shape coverage, not execution
of every function body or a full turbo-surf behavior certificate.
