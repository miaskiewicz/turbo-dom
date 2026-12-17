# DOM conformance work checklist for v0.8.11

## Active release work

Latest source-bound WPT result: the [verified five-lane packet](../harness/dom-wpt/evidence/v0.8.11-6d5ab1f1f/README.md)
records `6d5ab1f1fe56132f52de94fc039cb0deda6622e2`. All five lanes complete
451 variants without timeouts, harness errors or unsupported outcomes. Each
Chrome-mode runtime matches Chrome's 52,218 raw passes and 319 raw failures;
each strict runtime has 52,345 passes and 192 exact expected failures, with no
unexpected failures or XPASS. Conservative host limits remain 436 compared and
15 uncomparable variants per default runtime. The packet separately audits
oracle-only metadata/collector changes through `78b62a586`; that later commit
was not rebuilt or rerun. Coverage, mutation and other release gates remain
separate. The retained sandbox-blocked attempt is not a test verdict.

- [x] Review and merge the new 50 WPT variants and their adapters into the local release branch (`07cd50708`). Adapter limits remain open for validation.
- [x] Preserve the five 451-variant reports: npm and Rust against Chrome and strict WPT, plus Chrome against strict WPT. Keep raw failures, expected failures, unsupported cases, and provisional hosts distinct. [Verified archive](evidence/dom-conformance-v0.8.11/next50-02b4cee6b/README.md) records source `02b4cee6b`; rerun on final release source is still needed.
- [ ] Fix the npm Web IDL failures, rerun both modes against Chrome 158 and the pinned IDL, and record remaining gaps honestly.
- [x] Finish and verify the already in-flight flex shorthand, inner-group occlusion and image insertion changes (`e2af9384a`, `7c564a48c`, `41df7c080`). Do not start further v0.9.0 follow-up scope for v0.8.11.
- [x] Build a source-identified local release candidate for consumer validation: [candidate `09c7b0474`](../.evidence/local-rc-0.8.11-09c7b0474-20261216T222342Z/CANDIDATE.json). Rebuild or prove source closure if further production changes land.
- [x] Audit and update GitHub issues [#674](https://github.com/miaskiewicz/turbo-dom/issues/674), [#670](https://github.com/miaskiewicz/turbo-dom/issues/670), [#672](https://github.com/miaskiewicz/turbo-dom/issues/672) and [#673](https://github.com/miaskiewicz/turbo-dom/issues/673) with remaining gaps after the in-flight changes. All four remain open in v0.9.0.
- [x] Deliver the revised bounded #661, #640 and #656 issue scopes. General remaining work stays tracked in #674, #668, #670, #669, #672 and #673; frame ownership integration remains Surf work. Final-source release validation is still required.
- [ ] After all three consumer validations finish, run the full local mutation sweep, investigate survivors and timeouts, and rerun affected checks against the final source.
- [ ] During the final mutation phase, rerun the full 451-variant DOM battery on the same final source: Rust and npm in strict and Chrome modes, plus the pinned Chrome oracle. Record expected failures, unexpected failures, XPASS, unsupported cases, timeouts and adapter limits.
- [ ] Finish remaining local Rust, package, platform and release validations; document any checks that cannot run locally.
- [ ] Run the existing npm Vitest suite performance harness against v0.8.10 and the v0.8.11 candidate with comparable inputs. Compare JS and Rust CSS backends within v0.8.11 too; record measurements and limits.
- [ ] Rerun final-source CI after the Rust formatting, layout Clippy and JS complexity fixes; retain initial failed-gate logs alongside passing reruns.
- [ ] Cover the seven remaining core Rust coverage lines without lowering the gate or removing defensive guards; rerun the exact full gate.
- [ ] Fix npm source-test baseline failures. A same-host audit found 30 source failures, plus separate missing clone artifacts and sandbox-only failures. Recheck after the IDL changes and full package builds.
- [ ] Update root and crate documentation, changelogs, release notes, and this checklist after the final fixes and runs.
- [ ] Recheck the release branch, push it to origin, and keep the release ready for review without opening a PR or triggering remote CI.
- [ ] Sibling session `01a280d7-b9e1-7eb3-87fd-cbc0c97862a2` is checking turbo-surf, turbo-test and turbo-html2pdf builds. It has the updated candidate `09c7b0474` receipt. Finish all three build checks against the final candidate before starting mutation.

After the 50-case merge, the npm strict Web IDL baseline has 1,151 passes and 353 failures out of 1,504 checks. An in-progress targeted run has 1,382 passes and 122 failures; it is not a final release result. The npm fixes and both-mode reruns are in progress.

The [npm Web IDL fixes and evidence](evidence/dom-conformance-v0.8.11/npm-webidl/README.md) are merged. At the recorded source, strict mode has 1,489 passes and 15 raw failures; Chrome mode has 1,488 passes and 16 raw failures. One npm Signal prototype mismatch remains. The other raw failures include shared Chrome failures and a fullscreen API sample difference. Final-source reruns remain open.

The interim mutation sweep at `6c0f9a1e0` stopped before mutants because its browser-env baseline failed. The [event intrinsic and clock fixes](evidence/dom-conformance-v0.8.11/event-private-builtins/README.md) are merged; their full package run passed 2,030 tests with 10 existing ignores. The fresh interim sweep at `1c910fcd3` is paused at the user's request during its unmutated baseline; it has zero mutant outcomes. The final source needs its own validated inventory and sweep.

XPath constant descriptors were fixed and merged at `e1560636a`. The focused 64-case XPath IDL sample passed in npm strict mode, npm Chrome mode and Chrome 158. The full IDL battery still needs a post-merge run.

GitHub reports all twelve requested original issues closed under their revised scopes. Broader follow-ups remain open. SVG follow-up #667 tracks the user-approved remaining geometry deferral.

Abort Web IDL fixes merged at `a542c2542`; native Request/fetch compatibility was tested. The scoped AbortSignal prototype parent still differs from Web IDL. By user decision, v0.8.11 keeps Node compatibility and [issue #683](https://github.com/miaskiewicz/turbo-dom/issues/683) tracks reconciling both behaviors in v0.9.0.

The script-tree named-property adapter fix is merged. Its [focused five-lane evidence](evidence/dom-conformance-v0.8.11/script-tree-names-10f04963b/README.md) records 35 original assertions and 10 guard tests; the npm split global still does not model WindowProxy `has` or `delete`.

A diagnostic run at `11316ef83` found three npm owned-global host errors after the Web IDL changes. The [guard fix](evidence/dom-conformance-v0.8.11/owned-global-webidl/README.md) is merged at `ff6bb3c48`; all three fixtures pass their focused host checks in both modes. The full battery still needs a post-fix rerun.

The [five-lane diagnostic](evidence/dom-conformance-v0.8.11/post-webidl-11316ef83/README.md) is sealed with its three npm host errors. Rust Chrome completed 451 variants with 52,218 raw passes and 319 raw failures; Rust strict completed 451 with 52,345 passes and 192 expected failures.

The [post-guard five-lane run](evidence/dom-conformance-v0.8.11/post-guard-08859b401/README.md) completed at `08859b401`: both Chrome-mode runtimes match Chrome on all 451 named-result inventories and statuses; both strict runtimes have 52,345 passes, 192 expected failures, and zero unexpected failures or XPASS. All lanes report zero unsupported variants, host errors, or timeouts. This is interim evidence, not a final-source run.

The merged layout increments cover additional auto-height, float, grid, flex-column and nested transformed-owner cases. The column-flow increment `10303c440` passed 852 layout tests and 764 Chrome 158 controls. General flex, grid, and remaining auto-height cases stay open in #674.

Canvas source support includes proven rectangle draws, a private host-decoded video pixel seam, bounded ImageBitmap and OffscreenCanvas paths, bounded VideoFrame sources and conversions, and bounded data-PNG decoding. Snapshot work adds paint content joins and bounded rectangle, rounded, linear and cubic clip point evidence, including scroll cases. These are bounded increments; broader canvas and snapshot follow-ups remain open.

Surf, Test and HTML2PDF work belongs in the requested sibling session after the local release candidate build exists. Performance work stays deferred to a later agent. Do not file tickets for these tasks.

Earlier 401-variant measurement: the [five-run archive at clean source `1b6451543`](evidence/dom-conformance-v0.8.11/full-mode-1b6451543/README.md), independently verified with its portable verifier. All five runs complete the same 401 variants, with no host errors, unsupported variants or timeouts.

| Run at `1b6451543` | Raw named PASS | Raw named FAIL |
| --- | ---: | ---: |
| Pinned Chrome 158.0.8127.88 | 46,729 | 319 |
| npm Chrome mode | 46,729 | 319 |
| Rust Chrome mode | 46,729 | 319 |
| npm spec mode | 46,856 | 192 |
| Rust spec mode | 46,856 | 192 |

Both Chrome-mode candidates match all 47,048 raw oracle statuses, keyed by variant, name and same-name occurrence. This includes 319 shared WPT failures. The qualified comparator separately records 186 npm matches and 1,686 Rust matches, with zero qualified differences. It leaves 15 variants uncomparable in each candidate (`failing or duplicate Chrome test`), plus 45,141 npm and 43,641 Rust provisional named observations. These categories do not certify host fidelity and must not be added to raw PASS counts.

Both spec runs retain 192 raw FAILs: 189 processing-instruction cases, two click event type cases and one MathML relList case. The exact current-standard manifest classifies all 192 EXPECTED FAIL, with zero unexpected failures, XPASS, unverified cases or unscored observations at this source. Classification does not turn them into PASS.

Coverage is local Node 26.11.0 / macOS arm64 with the admitted default native parser, Promise and HTMLCollection payloads, plus the native Rust browser-env build on that machine. Other Node versions, WASM/fallback paths and foreign platforms are not covered by this run. The full enabled live harness had 1,067 tests: 1,055 PASS, zero FAIL and 12 optional skips at test concurrency two, before all eight battery artifacts were rebuilt. Its initial default-parallel gate had two native Range baseline deadline failures at the unchanged 12-second limits. Both logs remain; the concurrency-two rerun does not erase the first failure or establish its cause.

The `1b6451543` freeze includes the `f745bda03` [exact takeRecords assertion guard](../harness/dom-wpt/takerecords-assertion-guard.mjs), plus the canceled-event, generic eventPath, authored createDocument and PI attribute assertion guards. The full five-run rerun after these changes is complete. Their proof remains scoped to the exact routes and controls; it is not full host certification.

A [bounded repeat of the twelve formerly escaped npm assertion-neutralization slots](evidence/dom-conformance-v0.8.11/npm-historical-12-c566/README.md) at `c5668256d` records **10 caught, zero escaped, two unexecuted** across six exact fixtures and both modes. All 24 plain/instrumented baselines pass. The original XML hook changes exported Window helpers but reaches no replacement calls; provider identity rejection does not upgrade those two slots to caught. Separate current XML late controls reach the actual VM assertion twice in each mode and reject it; their eight workers and 12-second bound remain separate from the historical replay's 36 workers and unchanged 8-second bound. This does not certify all 401 adapters or repeat other historical mutation operations. The [full historical sweep](evidence/dom-conformance-v0.8.11/mutation-sweep-bc12ae6ec/README.md) and its earlier escape counts stay unchanged. The [earlier `5dc23323e` run](evidence/dom-conformance-v0.8.11/full-mode-5dc23323e/README.md) stays unchanged. Do not copy new receipts into old reports.

The [earlier `c5668256d` full run](evidence/dom-conformance-v0.8.11/full-mode-c5668256d/README.md) remains unchanged. The bounded twelve-slot replay above stays tied to that source; it is not a replay at `1b6451543`.

The [older `bc12ae6ec` baseline](evidence/dom-conformance-v0.8.11/full-mode-bc12ae6ec/README.md) generated the item lists below. They remain baseline history, not current failure counts. Checked rows retain their stated host and evidence limits. Full host validation remains open.

## Historical npm Chrome baseline: 14 unsupported variants

The baseline npm run did not support these variants. A targeted production rerun now passes all14 in both profiles (86 assertions each) on the supported local Node26/macOS native host, with the option omitted. These checked rows are conditional on that genuine host: default WASM and unavailable or unqualified payload paths remain unsupported; Node18/22 are outside this run. See the [sealed default proof](evidence/dom-conformance-v0.8.11/npm-observable-default-host/README.md). The `1b6451543` combined run confirms zero unsupported variants on that host. Foreign distribution and broader host validation remain pending.
- [x] `/dom/observable/tentative/observable-catch.any.html`
- [x] `/dom/observable/tentative/observable-drop.any.html`
- [x] `/dom/observable/tentative/observable-event-target.any.html`
- [x] `/dom/observable/tentative/observable-event-target.window.html`
- [x] `/dom/observable/tentative/observable-every.any.html`
- [x] `/dom/observable/tentative/observable-filter.any.html`
- [x] `/dom/observable/tentative/observable-find.any.html`
- [x] `/dom/observable/tentative/observable-first.any.html`
- [x] `/dom/observable/tentative/observable-flatMap.any.html`
- [x] `/dom/observable/tentative/observable-last.any.html`
- [x] `/dom/observable/tentative/observable-map.any.html`
- [x] `/dom/observable/tentative/observable-reduce.any.html`
- [x] `/dom/observable/tentative/observable-switchMap.any.html`
- [x] `/dom/observable/tentative/observable-take.any.html`

Targeted selector, table and attribute-map fixes are merged; see [selector replay](evidence/npm-selector-collections-0811/README.md), [table replay](evidence/npm-table-collections-0811/README.md), and [attribute-map replay](evidence/dom-conformance-v0.8.11/npm-named-node-map-reads/README.md). The `1b6451543` combined run confirms the raw Chrome-mode status matches on the measured host; it does not close provisional host proof.

## Historical npm Chrome baseline: 34 differing variants

These variants had at least one paired subtest status different from Chrome at `bc12ae6ec`. The later `1b6451543` run has zero raw status differences. Neither comparison certifies the host adapter.
- [x] `/dom/collections/HTMLCollection-as-prototype.html` (2 differing subtests; targeted real-realm replay matches Chrome)
- [x] `/dom/collections/HTMLCollection-delete.html` (1 differing subtest; targeted replay matches Chrome)
- [x] `/dom/collections/HTMLCollection-own-props.html` (2 differing subtests; tested native default matches Chrome; JS/WASM fallback remains open)
- [x] `/dom/collections/HTMLCollection-supported-property-indices.html` (2 differing subtests; tested native default matches Chrome; JS/WASM fallback remains open)
- [x] `/dom/collections/HTMLCollection-supported-property-names.html` (1 differing subtest; tested native default matches Chrome; JS/WASM fallback remains open)
- [x] `/dom/collections/namednodemap-supported-property-names.html` (3 differing subtests; targeted replay passes both modes)
- [x] `/dom/events/Event-dispatch-click.tentative.html` (2 differing subtests; targeted replay matches Chrome)
- [x] `/dom/events/Event-dispatch-throwing.html` (2 differing subtests; targeted replay matches Chrome)
- [x] `/dom/events/event-global-set-before-handleEvent-lookup.window.html` (1 differing subtest; targeted replay matches Chrome)
- [x] `/dom/historical.html` (3 differing subtests; targeted replay matches Chrome)
- [x] `/dom/nodes/Attr-prefix.html` (1 differing subtest; targeted replay matches Chrome)
- [x] `/dom/nodes/Document-getElementsByTagName.html` (1 differing subtest; tested native default matches Chrome; JS/WASM fallback remains open)
- [x] `/dom/nodes/Element-classlist.html` (5 differing subtests; targeted real-realm replay matches Chrome)
- [x] `/dom/nodes/Element-getElementsByTagName.html` (1 differing subtest; tested native default matches Chrome; JS/WASM fallback remains open)
- [x] `/dom/nodes/Node-childNodes.html` (1 differing subtest; targeted real-realm replay matches Chrome)
- [x] `/dom/nodes/Node-cloneNode-svg.html` (1 differing subtest; targeted replay matches Chrome)
- [x] `/dom/nodes/Node-cloneNode.html` (7 differing subtests; targeted replay matches Chrome)
- [x] `/dom/nodes/Node-contains-xml.xml` (1 differing subtest; targeted replay matches Chrome)
- [x] `/dom/nodes/Node-insertBefore.html` (6 differing subtests; targeted real-realm replay matches Chrome)
- [x] `/dom/nodes/Node-properties.html` (3 differing subtests; targeted replay matches Chrome)
- [x] `/dom/nodes/Node-replaceChild.html` (1 differing subtest; targeted real-realm replay matches Chrome)
- [x] `/dom/nodes/ParentNode-querySelector-host-pseudo-class.html` (1 differing subtest; targeted replay passes both modes)
- [x] `/dom/nodes/ParentNode-querySelector-xml-capitalization.window.html` (1 differing subtest; targeted replay passes both modes)
- [x] `/dom/nodes/ParentNode-querySelectorAll-scope-change.html` (1 differing subtest; targeted replay passes both modes)
- [x] `/dom/nodes/attributes-namednodemap.html` (5 differing subtests; targeted replay passes both modes)
- [x] `/dom/nodes/getElementsByClassName-14.htm` (1 differing subtest; targeted replay passes both modes)
- [x] `/dom/nodes/getElementsByClassName-20.htm` (1 differing subtest; targeted replay passes both modes)
- [x] `/dom/nodes/getElementsByClassName-21.htm` (1 differing subtest; targeted replay passes both modes)
- [x] `/dom/nodes/getElementsByClassName-22.htm` (1 differing subtest; targeted replay passes both modes)
- [x] `/dom/nodes/getElementsByClassName-25.htm` (1 differing subtest; targeted replay passes both modes)
- [x] `/dom/ranges/Range-cloneContents-around-shadow.tentative.html` (1 differing subtest; targeted replay matches Chrome)
- [x] `/dom/ranges/Range-extractContents-around-shadow.tentative.html` (1 differing subtest; targeted replay matches Chrome)
- [x] `/dom/window-extends-event-target.html` (2 differing subtests; targeted replay matches Chrome)
- [x] `/dom/xpath-result-single-node-value-nullable.html` (1 differing subtest; targeted replay matches Chrome)

Nine cases below pass a targeted Rust strict replay; Chrome behavior stayed unchanged. See [Rust evidence](evidence/dom-conformance-v0.8.11/rust-document-strict/README.md). The combined `1b6451543` raw results above include these fixes; broader host proof remains open.

## Historical Rust strict baseline: 19 non-PI failures

Each box is one failed WPT subtest in the baseline. Verify its standard and host before changing runtime behavior.

### `/dom/collections/HTMLCollection-as-prototype.html`

- [x] HTMLCollection as a prototype and setting own properties (targeted Rust strict replay passes)

### `/dom/events/Event-dispatch-click.tentative.html`

- [x] checkbox morphed into another type should not mutate checked state (expected WPT mismatch with current HTML)
- [x] radio morphed into another type should not steal the existing checked state (expected WPT mismatch with current HTML)

### `/dom/events/EventListener-handleEvent-not-callable-after-caught-exception.html`

- [x] reports a TypeError when the handleEvent getter caught an exception before returning a non-callable value (targeted Rust strict replay passes)
- [x] reports a TypeError when a previous listener caught an exception (targeted Rust strict replay passes)

### `/dom/historical.html`

- [x] Historical DOM features must be removed: xmlEncoding (targeted Rust strict replay passes)
- [x] Historical DOM features must be removed: xmlStandalone (targeted Rust strict replay passes)
- [x] Historical DOM features must be removed: xmlVersion (targeted Rust strict replay passes)

### `/dom/lists/DOMTokenList-coverage-for-attributes.html`

- [x] a.relList in http://www.w3.org/1998/Math/MathML namespace should be DOMTokenList. (expected WPT mismatch with current IDL)

### `/dom/nodes/DOMImplementation-createDocument.html`

- [x] createDocument test: undefined,"f::oo",null,"NAMESPACE_ERR" (targeted Rust strict replay passes)
- [x] createDocument test: "http://example.com/","f:o:o",null,null (targeted Rust strict replay passes)
- [x] createDocument test: "http://example.com/","f::oo",null,null (targeted Rust strict replay passes)
- [x] createDocument test: metadata for "http://example.com/","f::oo",null (targeted Rust strict replay passes)
- [x] createDocument test: characterSet aliases for "http://example.com/","f::oo",null (targeted Rust strict replay passes)
- [x] createDocument test: "http://example.com/","prefix::local",null,null (targeted Rust strict replay passes)
- [x] createDocument test: metadata for "http://example.com/","prefix::local",null (targeted Rust strict replay passes)
- [x] createDocument test: characterSet aliases for "http://example.com/","prefix::local",null (targeted Rust strict replay passes)

### `/dom/nodes/Document-cloneNode-base-url-xml.window.html`

- [x] Clone of an XHTML document with a <base> (targeted Rust strict replay passes)

### `/dom/nodes/querySelector-mixed-case.html`

- [x] Mixed HTML/SVG/MathML tree with various mixed-case attributes (targeted Rust strict replay passes)

Eight document-name cases below pass a targeted npm strict replay; Chrome mode is unchanged. See [document evidence](evidence/dom-conformance-v0.8.11/npm-strict-document/manifest.json).

## Historical npm strict baseline: 72 non-PI failures

Each box is one failed WPT subtest in the baseline. Verify its standard and host before changing runtime behavior.

### `/dom/collections/HTMLCollection-as-prototype.html`

- [x] HTMLCollection as a prototype should not allow getting .length on the base object (targeted strict replay passes)

### `/dom/collections/HTMLCollection-delete.html`

- [x] Strict name (targeted replay passes both modes)

### `/dom/collections/HTMLCollection-own-props.html`

- [x] Setting array index while indexed property exists (strict) (tested native default passes; JS/WASM fallback remains open)
- [x] Setting array index while indexed property doesn't exist (strict) (tested native default passes; JS/WASM fallback remains open)

### `/dom/collections/HTMLCollection-supported-property-indices.html`

- [x] Trying to set an expando that would shadow an already-existing indexed property (tested native default passes; JS/WASM fallback remains open)
- [x] Trying to set an expando with an indexed property name past the end of the list (tested native default passes; JS/WASM fallback remains open)

### `/dom/collections/HTMLCollection-supported-property-names.html`

- [x] Trying to set an expando that would shadow an already-existing named property (tested native default passes; JS/WASM fallback remains open)

### `/dom/collections/namednodemap-supported-property-names.html`

- [x] Object.getOwnPropertyNames on NamedNodeMap (targeted replay passes both modes)
- [x] Object.getOwnPropertyNames on NamedNodeMap of input (targeted replay passes both modes)
- [x] Object.getOwnPropertyNames on NamedNodeMap after attribute removal (targeted replay passes both modes)

### `/dom/events/Event-dispatch-throwing.html`

- [x] Throwing in event listener with a single listeners (targeted strict replay passes)
- [x] Throwing in event listener with multiple listeners (targeted strict replay passes)

### `/dom/events/EventListener-handleEvent-not-callable-after-caught-exception.html`

- [x] reports a TypeError when the handleEvent getter caught an exception before returning a non-callable value (targeted strict replay passes; Chrome mode matches pinned failures)
- [x] reports a TypeError when a previous listener caught an exception (targeted strict replay passes; Chrome mode matches pinned failures)

### `/dom/events/event-global-set-before-handleEvent-lookup.window.html`

- [x] window.event is set before 'handleEvent' lookup (targeted strict replay passes)

### `/dom/lists/DOMTokenList-coverage-for-attributes.html`

- [x] a.relList in http://www.w3.org/1998/Math/MathML namespace should be DOMTokenList. (expected WPT mismatch with current IDL)

### `/dom/nodes/Attr-prefix.html`

- [x] Attr.prefix present (MathML) (targeted strict replay passes)

### `/dom/nodes/DOMImplementation-createDocument.html`

- [x] createDocument test: undefined,"f::oo",null,"NAMESPACE_ERR" (targeted npm strict replay passes)
- [x] createDocument test: "http://example.com/","f:o:o",null,null (targeted npm strict replay passes)
- [x] createDocument test: "http://example.com/","f::oo",null,null (targeted npm strict replay passes)
- [x] createDocument test: metadata for "http://example.com/","f::oo",null (targeted npm strict replay passes)
- [x] createDocument test: characterSet aliases for "http://example.com/","f::oo",null (targeted npm strict replay passes)
- [x] createDocument test: "http://example.com/","prefix::local",null,null (targeted npm strict replay passes)
- [x] createDocument test: metadata for "http://example.com/","prefix::local",null (targeted npm strict replay passes)
- [x] createDocument test: characterSet aliases for "http://example.com/","prefix::local",null (targeted npm strict replay passes)

### `/dom/nodes/Document-cloneNode-base-url-xml.window.html`

- [x] Clone of an XHTML document with a <base> (targeted strict replay passes)

### `/dom/nodes/Document-getElementsByTagName.html`

- [x] Shouldn't be able to set unsigned properties on a HTMLCollection (strict mode) (tested native default passes; JS/WASM fallback remains open)

### `/dom/nodes/Element-classlist.html`

- [x] .supports() must throw TypeError (HTML node) (targeted strict replay passes)
- [x] .supports() must throw TypeError (XHTML node) (targeted strict replay passes)
- [x] .supports() must throw TypeError (MathML node) (targeted strict replay passes)
- [x] .supports() must throw TypeError (XML node with null namespace) (targeted strict replay passes)
- [x] .supports() must throw TypeError (foo node) (targeted strict replay passes)

### `/dom/nodes/Element-getElementsByTagName.html`

- [x] Shouldn't be able to set unsigned properties on a HTMLCollection (strict mode) (tested native default passes; JS/WASM fallback remains open)

### `/dom/nodes/Node-childNodes.html`

- [x] Iterator behavior of Node.childNodes (targeted strict replay passes)

### `/dom/nodes/Node-cloneNode-svg.html`

- [x] cloned <svg>'s xmlns:xlink attribute should have the right properties (targeted strict replay passes)

### `/dom/nodes/Node-cloneNode.html`

- [x] createElement(dir) (targeted strict replay passes)
- [x] createElement(font) (targeted strict replay passes)
- [x] createElement(frame) (targeted strict replay passes)
- [x] createElement(frameset) (targeted strict replay passes)
- [x] createElement(param) (targeted strict replay passes)
- [x] createElement(unknown) (targeted strict replay passes)
- [x] Node with custom prototype (targeted strict replay passes)

### `/dom/nodes/Node-contains-xml.xml`

- [x] Should throw TypeError if the arguments are wrong. (targeted strict replay passes)

### `/dom/nodes/Node-insertBefore.html`

- [x] Calling insertBefore with a non-Node first argument must throw TypeError. (targeted strict replay passes)
- [x] Calling insertBefore with second argument missing, or other than Node, null, or undefined, must throw TypeError. (targeted strict replay passes)
- [x] Calling insertBefore with a non-Node first argument on a leaf node DocumentType must throw TypeError. (targeted strict replay passes)
- [x] Calling insertBefore with a non-Node first argument on a leaf node Text must throw TypeError. (targeted strict replay passes)
- [x] Calling insertBefore with a non-Node first argument on a leaf node Comment must throw TypeError. (targeted strict replay passes)
- [x] Calling insertBefore with a non-Node first argument on a leaf node ProcessingInstruction must throw TypeError. (targeted strict replay passes)

### `/dom/nodes/Node-properties.html`

- [x] document.ownerDocument (targeted strict replay passes)
- [x] foreignDoc.ownerDocument (targeted strict replay passes)
- [x] xmlDoc.ownerDocument (targeted strict replay passes)

### `/dom/nodes/Node-replaceChild.html`

- [x] Passing null to replaceChild should throw a TypeError. (targeted strict replay passes)

### `/dom/nodes/ParentNode-querySelector-host-pseudo-class.html`

- [x] Using :host pseudo-class selector in shadow DOM (targeted replay passes both modes)

### `/dom/nodes/ParentNode-querySelector-xml-capitalization.window.html`

- [x] Child combinator (targeted replay passes both modes)

### `/dom/nodes/ParentNode-querySelectorAll-scope-change.html`

- [x] Change the scope of querySelectorAll (targeted replay passes both modes)

### `/dom/nodes/attributes-namednodemap.html`

- [x] an attribute set by setAttribute should be accessible as a field on the `attributes` field of an Element (targeted replay passes both modes)
- [x] setNamedItem and removeNamedItem on `attributes` should add and remove fields from `attributes` (targeted replay passes both modes)
- [x] setNamedItem and removeNamedItem on `attributes` should not interfere with existing method names (targeted replay passes both modes)
- [x] an attribute with a null namespace should be accessible as a field on the `attributes` field of an Element (targeted replay passes both modes)
- [x] an attribute with a set namespace should be accessible as a field on the `attributes` field of an Element (targeted replay passes both modes)

### `/dom/nodes/getElementsByClassName-14.htm`

- [x] document.getElementsByClassName(): case-insensitive (quirks mode) (targeted replay passes both modes)

### `/dom/nodes/getElementsByClassName-20.htm`

- [x] get elements in document then add element to collection (targeted replay passes both modes)

### `/dom/nodes/getElementsByClassName-21.htm`

- [x] delete element from collection (targeted replay passes both modes)

### `/dom/nodes/getElementsByClassName-22.htm`

- [x] move item in collection order (targeted replay passes both modes)

### `/dom/nodes/getElementsByClassName-25.htm`

- [x] verify spacing is handled correctly (targeted replay passes both modes)

### `/dom/nodes/querySelector-mixed-case.html`

- [x] Mixed HTML/SVG/MathML tree with various mixed-case attributes (targeted strict replay passes)

### `/dom/ranges/Range-cloneContents-around-shadow.tentative.html`

- [x] Range.cloneContents() when "<p>abc[def</p><div><shadow-root><span>InnerText</span></shadow-root><span>UnassignedText</span>}</div>" (the shadow is clonable): range.cloneContents() should clone the host with the shadow (targeted replay passes both modes)

### `/dom/ranges/Range-extractContents-around-shadow.tentative.html`

- [x] Range.extractContents() when "<p>abc[def</p><div><shadow-root><span>InnerText</span></shadow-root><span>UnassignedText</span>}</div>" (the shadow is clonable): range.extractContents() should clone the host with the shadow (targeted replay passes both modes)

### `/dom/window-extends-event-target.html`

- [x] EventTarget methods on Window instances are inherited from the EventTarget prototype (targeted strict replay passes)
- [x] window.addEventListener respects custom `this` (targeted strict replay passes)

### `/dom/xpath-result-single-node-value-nullable.html`

- [x] singleNodeValue should be nullable (targeted strict replay passes)

## Native collection portability

- [x] Fix the seven strict collection cases in JS/WASM fallback. The unchanged targeted variants now have 109 pass / 0 fail with addons disabled. See [fallback proof](evidence/dom-conformance-v0.8.11/npm-htmlcollection-fallback/README.md).
- [ ] Resolve the Chrome JS/WASM quiet-versus-throwing platform-object gap. Those seven raw Chrome assertions remain unsupported by pure JS Proxy traps; the qualified native backend supplies the real engine behavior.
- [ ] Verify native payloads on other supported platforms and Node versions. The measured native result is Node26.11.0 on macOS arm64. The prepared release now carries a separate Darwin-only API2 collection family with source-bound receipts; actual CI execution and complete assembly remain pending. The deployment minimum is metadata, not older-OS execution proof.

The prepared [release inventories](../PUBLISHING.md#optional-native-host-release-inventories)
also require four separate ABI147 Promise targets with known zero V8
pointer-compression/sandbox flags. These packaging/admission changes postdate
`1b6451543`; they do not upgrade its platform or host proof. Use the
[evidence index](DOM-CONFORMANCE-EVIDENCE.md) for retained summaries and the
[reusable harness](../harness/dom-wpt/README.md) for live tests. Retired interim
Markdown remains archive data, not current validation instructions.

## Reporting and validation

- [x] Track 189 PI, two click and one MathML relList expectations separately, with exact evidence and current-standard justification. Keep raw WPT results intact. See [classification evidence](evidence/dom-conformance-v0.8.11/strict-wpt-expected-failures/README.md).
- [x] Report expected failures, unexpected failures, unexpected passes, and stale or missing expectations. Raw assertions remain intact.
- [ ] Validate all 401 host adapters for Rust, npm, and Chrome; investigate assertion-mutation escapes and unexecuted controls.
- [x] Retain and independently verify all five source-matched `1b6451543` runs, raw pairings and strict classifications; keep provisional and uncomparable results separate.
- [x] Complete the full five-run selection at guarded source `1b6451543`, including takeRecords, canceled-event, generic eventPath, authored createDocument and PI attribute assertion guards; retain all new receipts, raw rows and classifications.
- [x] Repeat the exact twelve previously escaped npm neutralization slots at `c5668256d`: 10 caught, zero escaped, two unexecuted; retain separate actual XML late controls and all raw evidence.
- [ ] Complete broader historical mutation replay and all-401 host validation; the twelve-slot repeat does not cover other fixtures, engines or mutation families. Preserve prior sweep counts as historical evidence.
- [ ] Document any intentional Chrome-versus-standard behavior in code and in the repository deviation records.
- [ ] Merge verified fixes locally into the release branch and update this checklist with evidence. Do not open a PR or run remote CI.

The 189 PI expectations are excluded only from the two non-PI lists above; they remain raw WPT failures until the assertions pass. Two click failures and one MathML relList failure in the original 19 Rust cases are also classified as expected WPT mismatches against current standards; the original npm baseline instead had two unexpected passes for those cases. The `1b6451543` npm spec run now retains the same 192 expected raw failures as Rust. The original 19 and 72 lists remain as baseline history. See [current-standard evidence](evidence/dom-conformance-v0.8.11/pi-current-standard/README.md).
