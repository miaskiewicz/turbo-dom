# Adapter inventory and focused negative controls

This work audits the retained frozen 401 variants at base `566dd75e4` without rerunning the battery or rebuilding npm/native artifacts. A variant is not a distinct adapter: current dispatch uses 10 npm worker scripts, 14 Rust browser-env worker scripts and four Chrome worker scripts for this selection. The inventory covers all 1,203 engine/variant cells. Configured tool paths in dispatch are placeholders, not evidence that a worker executed.

`audit-before.json.gz` and `audit-after.json.gz` preserve exact input hashes, source module hashes, each route, planner labels, observed report fields and mutation results. They audit archived reports using the respective auditor sources. They do not update or replace the frozen archive's results. Full report selection and pinned Chrome identity checks run before per-row comparator mutations. Per-row mutation checks deliberately do not claim to validate whole-report selection identity again.

| Retained-report controls | npm | Rust browser-env |
| --- | ---: | ---: |
| Variants inventoried | 401 | 401 |
| Original variants independently comparable | 386 | 386 |
| Host evidence removal/corruption mutations | 314 | 266 |
| Independently assessable evidence mutations | 300 | 244 |
| Unchanged evidence mutations, before | 2 | 34 |
| Unchanged evidence mutations, after | 0 | 22 |
| Resource/name/harness integrity mutations | 1,203 | 1,203 |
| Independently assessable integrity mutations | 1,158 | 1,158 |
| Independently assessable integrity escapes | 0 | 0 |

Fifteen variants per candidate already have unclassified Chrome failures. A mutation rejected there cannot establish independent rejection, so those controls stay outside the independently assessed denominator. Matching statuses are never treated as proof of host fidelity.

## Findings and changes

The synchronous native `dom/abort/event.any.js` route runs assertion sentinels, but the planner had no provisional label for it. It now receives `abort-listener-assertion-proof`. The async AbortSignal route keeps its existing `virtual-clock` label. The original archive is unchanged.

The native File/FormData route declared a `windowHost` proof but the comparator did not require the emitted `fileHostProof` result. It now requires the strict boolean `true`. Missing, false, null and string claims fail closed. The host remains experimental and provisional.

Both engines suppress WPT report drawing for `dom/nodes/name-validation.html`. The source calls `setup({output:false})`, and the report emits `outputSuppressed:true`, but neither the planner nor comparator exposed this adaptation. It now receives the planner label `suppressed-harness-output`; runtime comparison, failure attribution and coverage retain the existing Window-host provisional category. Missing/corrupt suppression evidence prevents comparison. Four other native classic sources emitted suppression evidence without validating it: createHTMLDocument, classList, the active pseudo-class fixture and cloneNode. Those root markers are now required too. Their existing classic/Window provisional categories remain.

The remaining 22 unchanged native mutations concern duplicate aliases: five Range reports each expose `classicOrigin` and `classicParserTail` alongside the guarded `classicHost.origin` and `classicHost.parserTail`; the XML contains report exposes `contextualFragment` alongside guarded `classicHost.contextualFragment`. Focused negative tests verify that missing and corrupt canonical copies are rejected. The root aliases carry no additional proof.

## Live controls and exact limits

Fifteen focused tests passed with no skips. They include six executions of the frozen native document probe, whose SHA-256 matches the archived browser-env report. Four File host controls reject an omitted subtest, swallowed assertion and wrong assertion exception, and retain a genuine fixture failure. Two output controls use the real pinned WPT harness: output suppression leaves the rendered log absent; a generated-source mutant switches output back on and creates the log. Both retain one real pass and one real failure. These controls demonstrate native behavior for their synthetic fixtures, not equivalence to Chrome or fidelity of every source adaptation. npm output suppression has source and comparator checks here; no live npm suppression control ran.

All 193 affected planner/comparator/failure-oracle/coverage regression tests passed. The first regression attempt exposed nine synthetic fixtures missing the newly required suppression marker; fixtures were corrected and the complete affected set passed. No source guards, source bytes, budgets or assertions were weakened. The normal npm coverage gate also passed: 1,899 tests, 1,896 passed, zero ordinary failures, one existing conditional skip and two pre-existing TODO expected failures. Coverage is 100% lines/functions and 97.35% branches. The gate used copied existing native/WASM artifacts and linked dependencies; it did not build. The existing XML parity skip and TODO gaps remain unverified. No build, full WPT run, remote CI, push or PR occurred.

Chrome's 401 rows and four dispatch routes are inventoried only. No live Chrome control ran in this task. The source-to-binary relationship is still a caller-supplied claim. The audit's host-field inventory cannot establish the absence of an unreported adaptation. A generic unexpected `frameHost` example in the focused tests demonstrates that metadata can disappear and turn a provisional observation into an ordinary pass; known frozen frame sources have explicit required evidence. This illustrates why unknown metadata cannot certify a route.

The first commit-hook repetition hit the existing deep-tree tokenizer child timeout at its unchanged 30-second budget. Its full failure log is retained. The isolated seven-test file passed afterward, without changing code or the budget. The earlier full coverage run had also passed that case. No timeout cause is proven.

## Work still required after npm fixes

The frozen selection must first be replanned against the final clean npm/harness commit. Rebuild once with recorded inputs, then run npm, native and pinned Chrome one at a time. Preserve journals, binary hashes and exact source/resource identity. Run this report audit on the fresh archive as an extra guard, not a substitute for execution.

| Host family | Required positive and negative live control |
| --- | --- |
| Same/split realms, interface identity and exception brands | Real local exception and foreign exception; real pass and deliberately failing assertion; missing constructor/provider must be rejected. |
| Classic scripts, precreated load and staged frames | Global binding visibility, parser/document ordering and distinct frame intrinsics; omit/reorder a script or callback and verify incomplete/unsupported evidence. |
| Virtual tasks and observer checkpoints | Real timer/microtask/observer ordering; drop delivery, reorder checkpoints and exceed the existing bound without manufacturing completion. |
| Generated/source-rewritten assertion sentinels | Preserve expected subtest names and genuine failures; skip a generated row or swallow a failing assertion and reject the host proof. |
| XML/File/DOMParser/title/named globals and suppressed output | Check observable bytes/brands/document state against identical pinned Chrome controls; remove the provider, wrong namespace or output guard and require rejection or explicit provisional status. |

These are unresolved validation tasks. No untested family is called verified. The current evidence does not establish that all 401 adaptations preserve the original WPT host semantics.

## Reproduce the retained checks

Commands and native binary identity are in `validation.json`. Run the report audit with:

```sh
node harness/dom-wpt/adapter-validation.mjs docs/evidence/dom-conformance-v0.8.11/rerun-wpt-6a146a0049
```

The command writes JSON to stdout and does not launch a browser, probe or build. `hashes.json` covers retained audit JSON, logs and command metadata. The frozen archive's own verification remains separate.
