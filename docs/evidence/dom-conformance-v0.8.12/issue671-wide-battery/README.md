# Existing DOMTokenList battery audit

This extends the #671 follow-up beyond the six iteration IDs. All six files were
already in dom401/combined451. Nothing here adds DOM credit, changes upstream
assertions, changes expectations, or claims the whole battery passed.

The original four additional list files were fetched from the exact WPT revision
`e4262470e942d456c363f674c6b5eec749845aca`. Their SHA256 values match the existing
dom401 resource inventory; their Git blob IDs match the checked-in official WPT
manifest and GitHub's pinned source. The other sources/resources were copied
from the frozen local inputs. That frozen directory was not changed. Original
source bytes, hashes and raw reports are saved in `controls.json.gz`.
[WPT license](https://github.com/web-platform-tests/wpt/blob/e4262470e942d456c363f674c6b5eec749845aca/LICENSE.md).

## Actual npm results

Each row was run separately with both native and WASM parsers, in Chrome and
strict profiles. Node26.11.0, same copied qualified batch1 artifacts as the
owned-battery proof. No compile or Chrome process was started.

| Original upstream file | Native Chrome | Native strict | WASM Chrome | WASM strict |
| --- | --- | --- | --- | --- |
| Element-classlist |1420PASS|1420PASS|1420PASS|1420PASS|
| DOMTokenList-Iterable |6PASS|6PASS|6PASS|6PASS|
| DOMTokenList-iteration |6PASS|6PASS|6PASS|6PASS|
| DOMTokenList-stringifier |1PASS|1PASS|1PASS|1PASS|
| DOMTokenList-value |1PASS|1PASS|1PASS|1PASS|
| DOMTokenList-coverage-for-attributes |174PASS,1FAIL|174PASS,1XFAIL|174PASS,1FAIL|174PASS,1XFAIL|

All processes exited0 and all fixture completion statuses were0. The expected
175case coverage fixture retains its raw status1 row in every profile:

```
a.relList in http://www.w3.org/1998/Math/MathML namespace should be DOMTokenList.
assert_class_string: expected "[object DOMTokenList]" but got "[object Undefined]"
```

This is the exact pre-existing strict expectation `mathml-a-no-rellist-idl`.
Source closure,175case count, sorted-name inventory hash and failure-message
SHA256 match the existing strict fixture. No new expectation was added. Chrome
profile results are retained as raw FAIL; this audit did not launch Chrome and
does not assert that the current browser passes or fails that upstream row.
There were zero XPASS, unsupported rows, timeout rows or harness errors in these
runs. Across the four profiles there are6432raw PASS and4raw FAIL; two of those
FAIL match the existing strict XFAIL policy.

Element-classlist used the existing `selection-range-run.mjs --suite
token-contains` runner, preserving its original1420name inventory and canonical
runtime MutationObserver proof. The five lists used their existing battery
worker routes: `npm-event-same-realm-worker.mjs` for iteration and `worker.mjs`
for the other four. Each process receives the exact original resource closure.
The generic worker's existing host/adaptor limitations remain provisional.
These are scoped battery-route executions, not a new whole-controller run: the
small frozen input directory is not the full Git WPT checkout required by the
whole controller's manifest preflight.

Representative commands (absolute paths omitted):

```sh
node harness/dom-wpt/selection-range-run.mjs --suite token-contains \
  --wpt FROZEN_INPUTS --engine npm --parser native --mode chrome --out FRESH.json
TURBO_DOM_WPT_CONFORMANCE=spec TURBO_DOM_PARSER=wasm \
  node harness/dom-wpt/worker.mjs OWN_VERIFIED_INPUTS \
  dom/lists/DOMTokenList-value.html EXACT_RESOURCE_HASH_JSON
```

## Native Rust proof boundary

The existing batch1 `parity_probe` file is present, and historical document-probe
artifacts are retained. Their presence and file size do not prove an exact
current source/SDK build. This audit has no verified current document-probe
receipt, so it does not adopt an old binary as a fresh Rust pass. Existing batch7
Rust iteration proof remains historical and untouched. A fresh focused verified
Rust document-probe run is queued with the parent if required; no native build
was authorized in this lane. No Rust results were manufactured or suppressed.

## Concrete availability options

The remaining portable indexed-reflection blocker is demonstrated in the sibling
`issue671-owned-battery` witness. JavaScript Proxy invariants are not an adapter
or token algorithm bug. Neither pure JS nor standalone WebAssembly can install
the required engine exotic behavior in an arbitrary JavaScript host.

The existing implementation already uses public V8 interceptors, including
`PropertyCallbackInfo::ShouldThrowOnError`, so expanding supported Node targets
does not inherently require a V8 fork or Fast API changes. Genuine work is:

1. Build the unchanged or reviewed C++ host against each selected Node/V8 header
   set, architecture, ABI, pointer-compression and sandbox configuration. Add
   Linux/Windows toolchain builders rather than reusing the Darwin Mach-O or
   merely relaxing the runtime gate. Windows needs its proper Node import-link
   setup; Linux needs its real shared-library/runtime compatibility policy.
2. Extend the qualified inventory, loader artifact selection, package assembly
   and release checks only for targets actually built and executed. Node/V8 C++
   APIs are not the stable N-API boundary; an ABI number alone does not establish
   compatibility across untested Node/V8 builds. Preserve immutable exports,
   exact binary/header/source receipts and explicit unavailability elsewhere.
3. Run real indexed descriptor/Reflect/Object/strict-write controls, live
   mutation, realm borrowing, cleanup, isolate/worker and lifetime failure paths
   on each target, plus genuine C++ source line/branch instrumentation. Unsupported
   branch categories must be disclosed; no line-only or IR proxy100%claim.

Today `auto` selects the host only for the qualified built-in native parser on
Darwin arm64/Node26.11.0/V814.6/ABI147, compression0/sandbox0. Explicit
`collectionBackend:'native'` can request that same qualified host with a Node
WASM parser too; it throws if unavailable. WASM/injected parser `auto` remains
JS. Explicit native selection is not evidence that another target is supported.

A browser-only or other-engine WASM consumer would need its embedder to supply a
genuine native exotic-object provider, with the same live backing/realm and
cleanup semantics. Ordinary WASM imports returning JS Proxies do not solve the
invariant limit. Expanding those hosts is separate target work. Keeping the
existing safe JS fallback and explicit divergence is also a valid availability
policy, but does not complete universal Chrome reflection parity or close #671.
