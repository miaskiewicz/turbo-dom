# Processing-instruction pseudo-attributes

The frozen Chrome 158.0.8127.88 WPT control in `../final-wpt-7c1e278a9/chrome.json.gz` includes `processing-instruction-attributes.html` (755 subtests). Chrome fails its XML-invalid-value checks: for example, setting an attribute to U+0000 does not throw. The WPT expects `InvalidCharacterError`.

Browser-env follows Chrome for this case. It retains the supplied UTF-16 value in the instruction's attribute cache, even when the serialized data is not valid XML. A later write to `data` invalidates that cache and reparses the data. A clone reparses its data; adoption retains the source node's cache. The checked browser test covers these transitions. WPT outcomes must retain the Chrome failures; they are not passing conformance results.

## Validated deviation: pi-toggle-return

The [DOM toggleAttribute algorithm](https://dom.spec.whatwg.org/#dom-processinginstruction-toggleattribute) returns a boolean. The `pi-toggle-return` direct control observed `undefined` for add, retain and remove in Chrome 158.0.8127.88. Browser-env follows Chrome. The pinned control is `harness/dom-wpt/oracles/pi-toggle-chrome-158.json`; its collector and executable hashes are recorded there.

## Validated deviation: pi-attribute-range

The [character-data replacement algorithm](https://dom.spec.whatwg.org/#concept-cd-replace) moves a boundary inside removed data to offset zero. The `pi-attribute-range` direct control starts at offsets 12 and 17. Chrome retains those offsets when PI attribute writes shorten the data to 12 or seven units, and emits a characterData record. Browser-env follows Chrome. The pinned control is `harness/dom-wpt/oracles/pi-attribute-range-chrome-158.json`.

## Validated deviation: pi-attribute-trailing-markup

The [XML pseudo-attribute parsing grammar](https://www.w3.org/TR/xml-stylesheet/#dt-parsing) rejects trailing raw markup. In the `pi-attribute-trailing-markup` control, Chrome 158 retains `a` from `a="p">` and ignores the tail. Browser-env follows Chrome. Quoted `>` stays in the value, and malformed prefixes remain invalid. The pinned control is `harness/dom-wpt/oracles/pi-attribute-terminator-chrome-158.json`.

## Remaining Chrome ordering gap

A provisional native document-host run against the frozen WPT inputs matched all 755 Chrome statuses for `processing-instruction-attributes.html` and all 21 for `processing-instruction-attributes-greater-than.html`. For `processing-instruction-attributes-clone-and-range.html`, 128 of 136 statuses matched. Eight remain different: after cloning or reparsing modified data, Chrome can enumerate names in a different order from their source order. The implementation currently retains source order. These results do not establish full Chrome parity; the host suppresses test report drawing and all native outcomes remain provisional.

The npm runtime also follows the three pinned Chrome PI deviations. Its direct controls, method descriptors and remaining parser and clone-order gaps are recorded in [the npm PI evidence](../npm-pi-attributes/README.md).
