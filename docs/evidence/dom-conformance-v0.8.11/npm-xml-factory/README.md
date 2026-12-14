# npm XML document factory scope

The npm runtime supports `DOMImplementation.createDocument` and `Document.createProcessingInstruction` for constructed documents. The local factory tests cover namespace and content type, document element, doctype adoption, XML element case, processing-instruction character data, cloning, and XML serialization. A targeted Range-collapse run using WPT `dom/common.js` completed with all 186 npm subtest names and outcomes matching Chrome 158.0.8127.88.

This does not make npm `DOMParser` an XML parser: XML inputs there still use an HTML wrapper. The npm `window.HTMLDocument` constructor also currently aliases `Document`; consequently an XMLDocument passes `instanceof HTMLDocument`, unlike Chrome 158. Both are unresolved product limitations and must not be used to approve XML window fixtures. The U+FFFD processing-instruction decision and the separate emoji mismatch are recorded in `docs/evidence/dom-conformance-v0.8.11/xml-pi/README.md`.
