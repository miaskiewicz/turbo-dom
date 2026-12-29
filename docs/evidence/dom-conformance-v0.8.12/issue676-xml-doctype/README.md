# #676 narrow XML doctype serialization repair

The #674 XHTML snapshot check found a genuine npm runtime defect: real parsed
DocumentType publicId/systemId records were correct, but XMLSerializer dropped
both identifiers. This repair reads a frozen copy of genuine private doctype
identity before public nodeType/name access. XML output retains both IDs; the
ordinary HTML serializer keeps its previous bare DOCTYPE output. A reachable
raw module constructor with non-string identity is rejected before new guest
coercion. DOMImplementation's public WebIDL conversion remains unchanged.

XMLSerializer uses genuine private serializer and Node brands. Genuine
subclasses, borrowed serializers and other Window nodes work; forged objects
and Proxy wrappers fail before their getters. Owner-document profile policy
survives adoption and opposite-profile serializer use. Captured intrinsics
keep the new delimiter and identity paths free of guest prototype hooks.

## Independent oracle and explicit profile decision

The original60-row Chrome158 control retains actual iframe behavior, all raw
ID strings, quote cases and exceptions. npm has59 baseline rows because its
iframe has no active child document; that setup exception is retained. A
separate real second-runtime Window unit covers genuine foreign ownership;
it does not replace the original iframe row. The original16 ID combinations
are tested in both parser backends and both profiles, with parsed-document,
HTML serializer, private-brand, malformed raw-module and poisoned-hook units.

The maintained DOM-Parsing algorithm chooses apostrophe delimiters for IDs
containing quotation marks. Actual pinned Chrome158 keeps raw quotation-mark
delimiters. Decision `xml-doctype-id-quotes` records this difference explicitly.
Strict mode follows the algorithm; Chrome mode follows measured Chrome.
Neither path invents escaping or well-formedness errors. The v1 raw capture
remains in local evidence; v2 adds correct decision metadata without changing
any of its60 raw rows. The reviewed collector, original fixture, executable
hash and source hashes are retained. Profile registry validation passes.

## Actual focused unit coverage

Sixteen focused units pass in ordinary Node26.11/ABI147 and in an independent
actual Istanbul ESM execution. Uninstrumented Node source-line counters cover
32/32 changed nonblank production lines. Genuine source-mapped Istanbul
counters cover32/32 changed statements,31/31 mapped branch arms and3/3 new
functions. No ignore/exclusion, threshold change, synthetic private record,
MC/DC or generated IR metric is used. The raw counters, source maps,
production hashes, ordinary summary and projection script are in the packet.
This is changed-unit coverage, not a claim that the full runtime was exercised
by these16 tests. Earlier draft measurements remain separately preserved.

## Four original DOMParsing variants

All original e4262470 source/resource bytes are retained. Chrome uses genuine
application/xhtml+xml for xml-serialization.xhtml; it is never HTML-parsed or
script-extracted for npm. The three original HTML files run on a provisional
preparsed/split-VM host, with all original names and failures plus nine
verified intentional assertion-failure guards retained separately.

| Original variant | Chrome raw PASS/FAIL | Each npm profile/backend |
|---|---:|---:|
| XMLSerializer-serializeToString.html |27/6|21/12|
| DOMParser-parseFromString-xml-doctype.html |3/0|3/0|
| xml-parse-serialize-roundtrip.html |2/0|2/0|
| xml-serialization.xhtml |17/0|UNSUPPORTED,0 rows|

Every completed HTML lane has the exact fresh Chrome ordered names, complete
callbacks and verified negative guards. All six shared Chrome failures remain
raw FAIL. The six additional npm failures concern namespace prefix selection,
fragment namespace declarations and void-child namespace output. They remain
visible and are outside this narrow doctype repair. No broad namespace fix or
full DOMParsing/WPT pass is claimed. Strict-versus-Chrome doctype quote rules
have direct independent oracle and unit proof; npm's unavailable XHTML Window
host is not silently replaced or counted as passed.

The compressed packet stores all20 original captures, all55 Chrome IDs, each
npm configuration's38 executed HTML IDs and explicit unsupported XHTML row,
resource/script hashes, source/binary guards and driver text. This isolated
original-source lane earns zero new DOM expansion credit. Frozen401 triage
still stands at28/401, with373 unaccounted; it remains open.
