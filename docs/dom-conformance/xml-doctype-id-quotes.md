# XML doctype ID delimiters

Decision `xml-doctype-id-quotes` uses direct test `xml-doctype-id-quotes`.
The current algorithm is
https://www.w3.org/TR/DOM-Parsing/#dfn-xml-serializing-a-documenttype-node
and the maintained editor text is
https://w3c.github.io/DOM-Parsing/#dfn-xml-serializing-a-documenttype-node.
Its serialization-of-ID algorithm chooses apostrophe delimiters when the ID
contains a quotation mark, and quotation marks otherwise. XMLSerializer runs
without requiring well-formed output: this is not an escaping or general
invalid-character rejection rule.

The independently recorded Chrome158.0.8127.88 control in
`harness/dom-wpt/oracles/xml-doctype-0812-chrome158-v2.json` instead retains raw
quotation-mark delimiters, including ID contents with quotation marks,
apostrophes, NUL or lone UTF-16 units. `standardExpected` and `chromeObserved`
record that exact difference under control ID `xml-doctype-id-quotes`.
All60 raw rows, real iframe behavior and exceptions stay in the oracle.

Strict mode uses the recorded standard algorithm; Chrome158 mode preserves the
captured browser output. Profile selection follows the genuine private owner
document, including adoption and borrowed/opposite-profile serializers, not
public ownerDocument/name/publicId/systemId/nodeType properties. Internal readers
return a frozen copy of private identity; callers cannot mutate the record.
The HTML serialization path remains the original bare doctype form. Existing
namespace serialization is not rewritten.

The original e4262470 DOMParsing `xml-serialization.xhtml` quote assertions stay
unchanged. They must use a genuine XML MIME/CDATA/realm host, or remain honestly
unsupported; parsing that fixture as HTML or extracting selected assertions is
not a passing substitute. Any strict disagreement with those browser-targeted
assertions remains raw evidence and must be attributed separately.
