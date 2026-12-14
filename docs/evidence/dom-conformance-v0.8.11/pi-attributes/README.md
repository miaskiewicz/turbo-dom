# Processing-instruction pseudo-attributes

The frozen Chrome 158.0.8127.88 WPT control in `../final-wpt-7c1e278a9/chrome.json.gz` includes `processing-instruction-attributes.html` (755 subtests). Chrome fails its XML-invalid-value checks: for example, setting an attribute to U+0000 does not throw. The WPT expects `InvalidCharacterError`.

Browser-env follows Chrome for this case. It retains the supplied UTF-16 value in the instruction's attribute cache, even when the serialized data is not valid XML. A later write to `data` invalidates that cache and reparses the data. A clone reparses its data; adoption retains the source node's cache. The checked browser test covers these transitions. WPT outcomes must retain the Chrome failures; they are not passing conformance results.

## Validated deviation: pi-toggle-return

The [DOM toggleAttribute algorithm](https://dom.spec.whatwg.org/#dom-processinginstruction-toggleattribute) returns a boolean. The `pi-toggle-return` direct control observed `undefined` for add, retain and remove in Chrome 158.0.8127.88. Browser-env follows Chrome. The pinned control is `harness/dom-wpt/oracles/pi-toggle-chrome-158.json`; its collector and executable hashes are recorded there.

## Validated deviation: pi-attribute-range

The [character-data replacement algorithm](https://dom.spec.whatwg.org/#concept-cd-replace) moves a boundary inside removed data to offset zero. The `pi-attribute-range` direct control starts at offsets 12 and 17. Chrome retains those offsets when PI attribute writes shorten the data to 12 or seven units, and emits a characterData record. Browser-env follows Chrome. The pinned control is `harness/dom-wpt/oracles/pi-attribute-range-chrome-158.json`.

## Validated deviation: pi-attribute-trailing-markup

The [XML pseudo-attribute parsing grammar](https://www.w3.org/TR/xml-stylesheet/#dt-parsing) rejects trailing raw markup. In the `pi-attribute-trailing-markup` control, Chrome 158 retains `a` from `a="p">` and ignores the tail. Browser-env follows Chrome. Quoted `>` stays in the value, and malformed prefixes remain invalid. The pinned control is `harness/dom-wpt/oracles/pi-attribute-terminator-chrome-158.json`.

## Validated deviation: pi-attribute-reparse-order

The [DOM getAttributeNames algorithm](https://dom.spec.whatwg.org/#dom-processinginstruction-getattributenames) returns attributes in list order. In the `pi-attribute-reparse-order` control, Chrome parses `a`, `x`, `c` and returns `c`, `a`, `x`. The direct oracle is `harness/dom-wpt/oracles/pi-attribute-reparse-order-chrome-158.json`. Browser-env follows Chrome's observed bucket order for parsed data; live attribute changes retain their current list order.

A provisional native document-host run against frozen WPT inputs matched Chrome statuses for all 755 main, 136 clone/range and 21 raw-terminator rows. The host suppresses test report drawing; these are provisional observations, not a full conformance claim.

## Parsed attribute order control

`order-chrome-control.cjs` captured 140 HTML and XML cases in Chrome 158.0.8127.88. It covers one to 24 names, reverse insertion order, collisions, table growth, long names and Latin-1, BMP and astral names. Collector SHA-256: `9dc25bce1b683d7f0e58a288e33113c892d36a5b002948e7f55076ea7c2a040f`. Output SHA-256: `2fd02d8cbd78028960089d2e620483f49a25089093a476414439905fd45fcb02`. Chrome executable SHA-256: `61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`. The captured rows are `crates/turbo-dom/src/rtdom/pi_order_chrome158.json`; the native core test compares every recorded name list.

The native ordering model limits each parse to 1,000,000 bucket probes, including rehash work. If this limit is reached, it retains source order. The fallback keeps collision work bounded; order may differ from Chrome for such inputs.

`order-edge-chrome-control.cjs` adds 384 rows for hash lengths 3/4/7/8/16/17/32/33/48/49/96/97/128/256, deliberate bucket collisions, table growth, mixed Unicode and clone after removal. Collector SHA-256: `9044319d1f0a1747145ef6c9526ec32eccf0d6e4fc2962397c9b7d4982cd331f`. Output SHA-256: `2a0fd703048d9f9935343efb64a23232e24b3468dcdfe741405f5e40f4f6ada2`. The captured rows are `crates/turbo-dom/src/rtdom/pi_order_edge_chrome158.json`; it uses the same pinned Chrome executable.
