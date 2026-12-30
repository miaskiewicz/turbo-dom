# #676 current-source triage: seventeenth original batch

Source4adbc8436296f43735839ee2c98d3a730fa8bf8e adds prior metadata only to
stable enumeration repair7e3b924e6. All before/after source and addon guards
pass. No production edit, native build, original assertion change, issue edit
or new DOM expansion credit occurs. First plan preparation failed on isolated
surrogate names before any test launched; preserved logs distinguish that from
actual capture. Corrected well-formed JSON escapes only lone UTF-16 units for
serialization/digest, preserving every original name and assertion.

| Original variant | Fresh Chrome IDs |
|---|---:|
| dom/nodes/Document-createProcessingInstruction-xhtml.xhtml | 49 |
| dom/nodes/Document-createProcessingInstruction.html | 49 |
| dom/nodes/Document-getElementsByTagName-xhtml.xhtml | 10 |
| dom/nodes/Node-contains-xml.xml | 8 |
| dom/nodes/processing-instruction-attributes-clone-and-range.html | 136 |
| dom/nodes/processing-instruction-attributes-greater-than.html | 21 |
| dom/nodes/processing-instruction-attributes.html | 755 |
| dom/observable/tentative/observable-take.any.js | 6 |
| dom/ranges/Range-cloneContents-around-shadow.tentative.html | 5 |
| dom/ranges/Range-extractContents-around-shadow.tentative.html | 13 |
| dom/traversal/TreeWalker-traversal-reject.html | 6 |
| dom/traversal/TreeWalker-traversal-skip-most.html | 2 |

Fresh Chrome and native Chrome mode have1060 original rows:767PASS/293rawFAIL.
Native strict has871PASS/189rawFAIL. Default WASM executes1054rows per mode:
Chrome761PASS/293FAIL; strict865PASS/189FAIL. Observable-take remains honestly
UNSUPPORTED/0rows in both default WASM modes; its6 original IDs stay inventoried
as unexecuted. All completed lanes retain exact historical/fresh names, callback
completion, resources and actual mode evidence. Native/WASM Chrome statuses
match fresh Chrome for every executed row. No product-only Chrome mismatch.

Strict has104 status differences from Chrome:28 PI-target rows,40 clone/range
rows,16 greater-than rows and20 attribute/value/reparse rows. Existing explicit
PI profile decisions cover those algorithm families. All189 failures shared
by strict and Chrome remain raw FAIL. This packet does not invent XFAIL labels,
claim every old WPT assertion matches the current standard, or hide failed
observations. Complete raw names/messages remain available for further triage.

## Exact XML-host qualification

The three outer XML sources (XHTML PI49, XHTML tag-query10, XML contains8) use
the unchanged bounded SAXES6.0.0 post-parse XML-window host. All67 IDs per
configuration remain explicitly provisional. Namespace/CDATA/MIME setup and
exact SAXES/dependency hashes are retained. The XML tree is built with product
DOM classes after SAXES parsing; it does not prove the native or WASM product
XML parser. Requested native/WASM run labels describe setup options, not the
XML parser used by this adapter. Input encoding is explicitly not modeled.
Each summary keeps actual route, host classification and full window-host
metadata. Chrome independently uses the genuine XML MIME route. No XML input
is HTML-parsed, no selected assertions are extracted and no helper is changed.

Other HTML originals keep their actual guarded/provisional route metadata;
this is not full browser Window/realm proof. The packet preserves all60 reports,
including unsupported outcomes and XML host qualifications. Frozen401 triage
now accounts for196 unique variants, with205 unaccounted. Classification is
not an all-product-pass count. #676 stays open. Native strict key-order,
portable strict-call and default WASM availability limits remain explicit.
