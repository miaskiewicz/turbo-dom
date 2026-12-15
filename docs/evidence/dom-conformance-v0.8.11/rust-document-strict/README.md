# Rust document names and clone base

The bounded decisions preserve pinned Chrome 158 in default mode and use current DOM/HTML algorithms in spec mode.

`create-document-qualified-name` / direct `create-document-first-colon-remainder`: https://dom.spec.whatwg.org/#validate-and-extract . Current validation retains the entire local name after the first colon. Chrome 158 instead splits strictly and discards later parts. `f:o:o` creates localName `o` in Chrome and `o:o` in spec; `f::oo` throws in Chrome and succeeds with a namespace in spec. Namespace binding rules and argument/doctype conversion order stay intact. The policy reads the real implementation owner document. It does not change createElementNS or setAttributeNS.

`xml-document-clone-base` / direct `xml-document-shallow-clone-base`: https://dom.spec.whatwg.org/#concept-node-clone . Current document cloning copies its effective base URL into a private base URL override; HTML base elements still take priority: https://html.spec.whatwg.org/multipage/urls-and-fetching.html#document-base-url . Chrome 158 drops that override for a shallow XHTML clone. Only spec XML document clones receive the new override; Chrome and HTML document cloning retain their prior paths.

The direct oracle is `harness/dom-wpt/oracles/rust-document-strict-chrome158.json`, derived explicitly from untouched normal-wrapper output `test/fixtures/rust-document-strict-chrome158.json`. Probe and collector were independently source-reviewed; their hashes and exact browser pin are retained. The 17 custom rows are bounded observations, not full API or platform certification. No WPT source/assertion or V8 fork is changed.

The final source commit is `66f4f6484`. Four unchanged original WPT worker runs retain exact resource hashes and actual fd3 mode receipts: 437 rows per mode. Spec passes all 437, fixing the eight createDocument rows and the shallow XHTML clone row; Chrome retains exactly its prior 428 passes and nine failures. No WPT assertion, expectation or source is changed.

The existing native XML host guard had hardcoded the Chrome shallow-base result. Its v2 proof now binds the selected mode and checks every prior URL/clone condition with that mode's expected shallow result. Production admission rejects missing mode, mismatched policy and v1 downgrade. Legacy v1 is accepted only through an explicit trusted historical-validation option, never through report data. Both actual native wrong-policy mutations reject before the WPT source runs; positive and negative consumer controls are retained.

The full native unit gate passes 1,741 tests, zero failures, ten ignored. All 23 unfiltered `<unknown>` console messages match the prior clean baseline multiset. The unchanged normal required-addon commit hook passes 2,336 tests: 2,333 pass, zero failures, one skip and two existing TODOs; 100% lines/functions and 97.50% printed branches. The first hook stopped before tests because this isolated checkout lacked ignored WASM package directories; copying the reviewed existing payloads restored the normal setup. Both logs remain retained. No threshold or deadline was lowered.

Own native probes and parser addon were built with an isolated copy-on-write target seeded from the prior local cache. Final read-only artifact copies and exact SDK hashes are retained. This is local incremental build evidence, not a hermetic or independent build attestation. The reviewed real Mac Promise payload was required for the JS gate; its receipt is saved, no native binary is committed. A V8 fork was not changed.

`raw-proof.json.gz` holds exact logs, four final worker reports, source patch, wrong-policy controls and independent review. `manifest.json` hashes the source, artifacts and every packed entry. The 189 unrelated PI failures are not suppressed or reclassified by this feature. No new full401 run, broad API certification, controlled timing result or Rust coverage measurement is claimed.

Run `python3 verify.py` for portable archive/hash, mode-receipt and targeted-count checks. It does not execute WPTs or certify the unmeasured surface.
