# Foreign attribute selector case

`foreign-attribute-selector-case` is a direct control. [HTML Standard §4.16.2](https://html.spec.whatwg.org/multipage/semantics-other.html#case-sensitivity-of-selectors) requires case-sensitive comparison for attributes on non-HTML elements. In an HTML document, a single SVG `viewBox` attribute must therefore not match `[viewbox]`.

Pinned Chrome 158 instead matches it. The source-pinned direct control and wider mutation, namespace, stylesheet, XML, UTF-16 and adoption observations are in `harness/dom-wpt/oracles/svg-selector-case-chrome-158.json`. The collector records the executable and probe hashes. Chromium's [selector checker](https://chromium.googlesource.com/chromium/src/+/e9f3e0ee5fa74caea075111cb9f2dfd14facde54/third_party/blink/renderer/core/css/selector_checker.cc) documents its case-insensitive comparison for non-HTML attributes in HTML documents. This code deliberately follows the observed Chrome behavior.

The frozen WPT `dom/nodes/querySelector-mixed-case.html` remains uncomparable: Chrome fails an earlier assertion and the later `s` value modifier is unsupported in Chrome 158. This direct control does not classify the full WPT as a match.
