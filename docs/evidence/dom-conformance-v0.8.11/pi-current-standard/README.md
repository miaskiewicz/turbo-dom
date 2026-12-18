# PI attribute current-standard repair

This feature keeps `domConformance: "spec"` aligned with the retrieved current standards. It does not redefine spec mode to match the WPT-referenced proposal. Original WPT results and expectations remain unchanged.

## Standards and mismatched WPT assertions

DOM was read on 2026-12-15. Its current snapshot link identifies revision `dcd2afda27250eb3e76b1c1b0a80d4ab4625bf56`. The [ProcessingInstruction setAttribute steps](https://dom.spec.whatwg.org/commit-snapshots/dcd2afda27250eb3e76b1c1b0a80d4ab4625bf56/#dom-processinginstruction-setattribute) check a valid attribute local name. They do not require XML Name or reject values outside XML Char. The pinned WPT `e4262470e942d456c363f674c6b5eec749845aca`, `dom/nodes/processing-instruction-attributes.html` (SHA-256 `548db2d2e27ec4258022dab01e475879290399b5f1281d5b5c9c189c8c6e166c`), explicitly associates its newer XML Name/Char assertions with [DOM PR 1524](https://github.com/whatwg/dom/pull/1524). This recording establishes a mismatch with the retrieved standard; it does not assert the proposal's merge status from an inaccessible PR page.

The stock strict archive records 132 invalid-name failures and 56 invalid-value failures per engine. Those 188 cases remain strict WPT failures here. No expectation suppression or draft profile is introduced. Tests deliberately retain current-DOM acceptance of `$draft-name`, `0draft-name`, and a NUL value.

A further WPT HTML-parser case expects `a=">"` to survive intact. The [HTML processing instruction data state](https://html.spec.whatwg.org/multipage/parsing.html#processing-instruction-data-state) emits the PI token upon `>` without consulting quotes. Thus the parsed data remains `a="`, and this one failure also remains. The other three sources in that WPT case already pass.

## Standards-backed fixes

The [DOM update-data-from-attributes algorithm](https://dom.spec.whatwg.org/commit-snapshots/dcd2afda27250eb3e76b1c1b0a80d4ab4625bf56/#update-data-from-attributes) escapes only ampersand, less-than, greater-than and double quote. Spec mode now keeps literal NBSP in HTML and literal tab/LF/CR in XML. The [W3C pseudo-attribute value rules](https://www.w3.org/TR/2010/REC-xml-stylesheet-20101028/#dt-pseudoattvalue) replace references and remove surrounding quotes; they do not normalize literal whitespace. Spec mode now preserves literal tab/LF/CR when parsing PI data.

These changes address 16 stock strict failures per engine: eight serialization assertions and eight literal-whitespace parsing assertions. Chrome mode retains its pinned HTML NBSP/XML whitespace escaping and whitespace normalization. Mode belongs to the private owning document/tree, including adoption and reparsing. Native core's original static serialization API preserves its previous Chrome behavior; a tree-mode-aware companion is used by browser-env.

## Validation

The same shared regression source runs in npm and native contexts for both modes. It checks setter serialization, parsed whitespace, numeric references, clone/reparse, characterData observer oldValue, live Range offsets, current-DOM validation and HTML termination. Original pinned PI WPT files are replayed unchanged in both modes. All reports remain provisional document-host results; this is no full DOM certification.

Fresh pinned Chrome observations are in `chrome158-v1.json`; independently reviewed exact collector/probe identities are in `probe-source-review.json`. Native and npm mode tests pass. The original source replays in `wpt-summary.json` retain every named status and confirm exactly 16 fail-to-pass changes per spec engine and zero Chrome-mode changes.

| Mode, both engines | Main pass/fail | Clone/range pass/fail | Greater-than pass/fail |
| --- | ---: | ---: | ---: |
| chrome-158 | 546/209 | 96/40 | 5/16 |
| spec | 566/189 | 136/0 | 21/0 |

`targeted-proof.json.gz` is a JSON map of exact UTF-8 logs, original worker outputs/traces and generated-loader diagnostics. `validation-manifest.json` hashes each packed file, source/binary identity and initial rejected/corrected attempts. These source/build records are local claims, not independent hermetic attestation. `stock-failure-analysis.json` lists all 205 original strict failure identities and their standards classification. It is analysis only and does not feed score filtering.

Repeat the bounded original-source check after building a matching document probe:

```sh
node docs/evidence/dom-conformance-v0.8.11/pi-current-standard/run-targeted.mjs \
  /path/to/feature /path/to/pinned/wpt /private/tmp/new-pi-proof \
  /path/to/matching/wpt_document_probe
```

The runner requires a fresh output directory, checks exact pinned resource hashes and mode receipts, preserves every worker result, and rejects any missing name, regression or unexpected change. The CSS addon in this recording is the unchanged frozen stock869 artifact; parser and native document probe were rebuilt locally from this feature source. No source was changed in the V8 derivative or SDK.
