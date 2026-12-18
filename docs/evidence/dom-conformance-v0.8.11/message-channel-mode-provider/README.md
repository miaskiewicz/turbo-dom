# Scoped MessageChannel host proof

Clean source `cc71580e22497a74a6cf7ab3af0d0ba545fe6651` runs the original pinned
`/dom/events/Event-dispatch-order-at-target.html` in both npm policies. Spec mode
passes all five assertions. Chrome mode retains `[0, 1, 1, 1, 0]`, matching the
previous frozen Chrome 158 row on identical fixture and harness bytes. Each npm
run records two genuine mode controls, for its independent runtime Windows.
No WPT assertion was changed, added, suppressed or relabeled.

This follow-up did not launch Chrome. `chrome-stock-target-row.json` is an exact
row extracted from the earlier immutable stock report, whose full byte hash,
Chrome executable hash and archive commit are in `manifest.json`. Its three
failing WPT assertions remain failures. This is not a new Chrome control or a
full 401-variant rerun. `spec-score.json` uses the original WPT expectations
without a Chrome input.

The host proof admits only privately registered runtime channel/port
constructors, including distinct spec proxies. Private channel pairs retain
local constructor allocations. It pins the canonical port sender, EventTarget
methods and MessagePort superclass, then checks mode policy, genuine in-flight
Event state and queued delivery in both directions through both listener APIs.
The worker awaits this proof before loading the authored WPT script.

The independent mutation replay rejects same-Window references, intercepted
public port setters, plain/stale/active-dispatch callback forgeries, conditional
fake constructors and conditional fake superclasses in both modes. Normal
commit hooks pass: 2,232 tests, 2,229 pass, zero ordinary failures, one skip and
two pre-existing TODOs; 100% lines/functions and 97.41% printed branches. The
focused host/cohort run passes 25 tests without skips. Raw logs remain packed.

These npm host outcomes remain provisional. The proof does not certify
structured cloning, port transfer, cross-realm delivery or broad hardening of
public `__other`/`__listeners` state. The original stock timeouts and historical
reports remain unchanged. The parser/CSS addons are reused frozen stock 869
artifacts; this JavaScript-only fix does not claim a fresh native rebuild.

`manifest.json` binds the clean source tree, 433 runtime/harness source files,
packed and unpacked output bytes, addon hashes, WPT resources and exact prior
Chrome report. Source commits are `c0fef802e` and `cc71580e2`; the later evidence
commit changes documentation only.
