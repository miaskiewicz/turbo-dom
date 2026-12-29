# #676 current-source triage: seventh original batch

This capture uses stable enumeration repair source
7e3b924e6683b35902e25255597d6968c827dba6. All before/after source and addon
guards pass. No production edit, native build, original assertion change,
issue change or new DOM expansion credit occurs.

| Original variant | Fresh Chrome IDs |
|---|---:|
| dom/lists/DOMTokenList-coverage-for-attributes.html | 175 |
| dom/lists/DOMTokenList-iteration.html | 6 |
| dom/lists/DOMTokenList-stringifier.html | 1 |
| dom/lists/DOMTokenList-value.html | 1 |
| dom/nodes/Element-classlist.html | 1420 |
| dom/nodes/DOMImplementation-createDocument.html | 434 |
| dom/nodes/DOMImplementation-createHTMLDocument.html | 13 |
| dom/nodes/Document-constructor.html | 5 |
| dom/nodes/Document-createAttribute.html | 36 |
| dom/nodes/Document-adoptNode.html | 7 |
| dom/nodes/Document-cloneNode-base-url-xml.window.js | 3 |
| dom/nodes/DocumentFragment-getElementById.html | 6 |

Fresh pinned Chrome158 and both native/WASM Chrome modes have2107 original
rows:2097PASS and10rawFAIL. Every historical and fresh ordered name matches.
Both strict modes have2106PASS and1shared rawFAIL. All60 reports complete,
with exact original resources, child exits and actual trusted profile guards.

The shared MathML a.relList175th attribute-coverage row remains raw FAIL in
Chrome and every npm lane. The original source expects DOMTokenList but all
actual hosts expose undefined. No Chrome expectation or unsupported row is
invented to erase it. All other174 attribute rows, all6 original iteration
IDs and all1420 Element-classlist rows pass in both parsers/profiles.

The remaining9 Chrome-mode failures are8 createDocument qualified-name rows
and1 XHTML clone-base row. Strict passes those9 under the existing explicit
`create-document-qualified-name` and `xml-document-clone-base` decisions.
Every raw Chrome exception/message and strict result remains in the packet;
those standard-versus-Chrome distinctions are not new runtime bugs.

Existing guarded-createdocument and runtime-DOMParser/split-Window host models
stay explicitly provisional where the approved harness says so. This does not
turn a hosted adapter into full browser Window proof. No qualified optional
native lane is substituted for default WASM. The separate native strict
own-key order gap and five portable Chrome strict-call failures stay open as
already documented; these methods do not exercise away those limits.

Frozen401 triage now accounts for76 original variants, with325 unaccounted.
This is not whole401 acceptance. Exact runtime source per packet remains
visible; earlier source-scoped reports are not relabeled as this HEAD.
