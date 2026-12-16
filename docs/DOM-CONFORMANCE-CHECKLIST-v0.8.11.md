# DOM conformance work checklist for v0.8.11

Baseline: full 401-variant run at source `bc12ae6ec`, with Chrome 158.0.8127.88. These unchecked items record baseline observations, not the current state of work. Check an item only after a rerun proves it is fixed. An item may overlap another item. See the [run evidence](evidence/dom-conformance-v0.8.11/full-mode-bc12ae6ec/README.md).

## npm Chrome mode: 14 unsupported variants

The baseline npm run did not support these variants. A targeted production rerun now passes all14 in both profiles (86 assertions each) on the supported local Node26/macOS native host, with the option omitted. These checked rows are conditional on that genuine host: default WASM, Node18/22 and unavailable payloads remain unsupported. See the [sealed default proof](evidence/dom-conformance-v0.8.11/npm-observable-default-host/README.md). Foreign distribution and the final combined401 run remain pending.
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

Targeted selector, table and attribute-map fixes are merged; see [selector replay](evidence/npm-selector-collections-0811/README.md), [table replay](evidence/npm-table-collections-0811/README.md), and [attribute-map replay](evidence/dom-conformance-v0.8.11/npm-named-node-map-reads/README.md). A combined 401-variant rerun remains pending.

## npm Chrome mode: 34 differing variants

These variants have at least one paired subtest status different from Chrome. This is a raw comparison; it does not certify the host adapter.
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

Nine cases below pass a targeted Rust strict replay; Chrome behavior stayed unchanged. See [Rust evidence](evidence/dom-conformance-v0.8.11/rust-document-strict/README.md). A combined battery rerun remains pending.

## Rust strict mode: 19 non-PI failures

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

Eight document-name cases below pass a targeted npm strict replay; Chrome mode is unchanged. See [document evidence](evidence/dom-conformance-v0.8.11/npm-strict-document/README.md).

## npm strict mode: 72 non-PI failures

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
- [ ] Verify native payloads on other supported platforms and Node versions. The current native result is Node 26 on macOS arm64 with a matching optional payload; the payload is local and ignored by Git.

## Reporting and validation

- [x] Track 189 PI, two click and one MathML relList expectations separately, with exact evidence and current-standard justification. Keep raw WPT results intact. See [classification evidence](evidence/dom-conformance-v0.8.11/strict-wpt-expected-failures/README.md).
- [x] Report expected failures, unexpected failures, unexpected passes, and stale or missing expectations. Raw assertions remain intact.
- [ ] Validate all 401 host adapters for Rust, npm, and Chrome; investigate assertion-mutation escapes and unexecuted controls.
- [ ] Rerun Rust and npm in strict and Chrome modes. Record raw and classified results and compare with pinned Chrome 158.
- [ ] Document any intentional Chrome-versus-standard behavior in code and in the repository deviation records.
- [ ] Merge verified fixes locally into the release branch and update this checklist with evidence. Do not open a PR or run remote CI.

The 189 PI expectations are excluded only from the two non-PI lists above; they remain raw WPT failures until the assertions pass. Two click failures and one MathML relList failure in the original 19 Rust cases are also classified as expected WPT mismatches against current standards; the original npm run instead has two unexpected passes for those cases. The original 19 and 72 lists remain as baseline history. See [current-standard evidence](evidence/dom-conformance-v0.8.11/pi-current-standard/README.md).
