# XML processing-instruction WPT control

Pinned Chrome for Testing 158.0.8127.88 ran the original WPT XML fixture. Its result has 49 subtests, 14 failures, and a complete harness result. The WPT expects a U+FFFD processing-instruction target to be accepted; Chrome throws `InvalidCharacterError`. The browser-env implementation retains Chrome's behavior, so its WPT report records that subtest as a failure. The two engines differ on other name characters; this observation does not establish full parity.

The `chrome-158.json` SHA-256 is `47d12629cca1c210401f2c05a69f2d3fd5434f65722f1bad441d27bbdbc61d17`. The WPT revision is `e4262470e942d456c363f674c6b5eec749845aca`. Fixture `dom/nodes/Document-createProcessingInstruction-xhtml.xhtml` SHA-256: `54c319ffad173ad863b5be7497b20437b83d826d3e9f35ca384f821de61bb394`; helper `dom/nodes/Document-createProcessingInstruction.js` SHA-256: `6fa1cd8c8cf172ff86e130138b8be634d54c53c53bce3bd7135b542007279a65`. Runner `harness/dom-wpt/xml-chrome-worker.mjs` SHA-256: `e883b3d4089386c66dd9c773d431b7f1b27146c3cb86d579b331010c646d7b49`. Chrome executable SHA-256: `61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`.

## Validated deviation: pi-replacement-character

The DOM Standard's [createProcessingInstruction](https://dom.spec.whatwg.org/#dom-document-createprocessinginstruction) delegates target validation to the XML Name production. XML 1.0 Fifth Edition permits U+FFFD as a NameStartChar, so the standard expects `document.createProcessingInstruction('\ufffd', 'x')` to return a ProcessingInstruction. The exact WPT source is `dom/nodes/Document-createProcessingInstruction-xhtml.xhtml`, variant `/dom/nodes/Document-createProcessingInstruction-xhtml.xhtml`, subtest `Should get a ProcessingInstruction for target "\ufffd" and data "x".` Its source and helper hashes and WPT revision are above.

The direct control `harness/dom-wpt/oracles/xml-pi-name-chrome-158.json` runs the call in an XHTML window in Chrome for Testing 158.0.8127.88. It records `InvalidCharacterError` rather than the standard's expected node. Separate HTML and DOMParser document cases in that artifact show the same result. Browser-env and the npm runtime deliberately retain Chrome's U+FFFD rejection for this exact case; the WPT subtest stays reported as a failure. The separate emoji target is covered by the record below.

The direct control collector is `scripts/xml-pi-name-chrome-control.mjs`; its SHA-256 is `94736205ec4642ce68f3413363983c4fc456863cba0eacf494532323f9aa39f6`. The direct oracle SHA-256 is `1d4231fa399a11bf2b9a915879971ecb6c572625860233b885b995fa77d3f5db`. The pinned binary hash is listed above. The XML Name grammar is specified at https://www.w3.org/TR/xml/#NT-Name.

The npm implementation is marked in `src/runtime/dom.mjs`; its paired runtime test checks the same U+FFFD case against the direct Chrome observation. The registry records both implementation locations for this one exact deviation.

## Validated deviation: pi-emoji-target

The XML NameStartChar production includes U+1F600. The exact XHTML WPT expects that target to be accepted. The pinned Chrome 158 direct control in `harness/dom-wpt/oracles/xml-pi-emoji-chrome-158.json` throws `InvalidCharacterError`; the HTML, XML and XHTML document controls agree. Browser-env deliberately rejects this exact target to match Chrome. This does not claim parity for other supplementary characters. The collector is `scripts/xml-pi-emoji-chrome-control.mjs`.

The [DOM Standard](https://dom.spec.whatwg.org/#dom-document-createprocessinginstruction) uses XML Name validation. The exact subtest is `Should get a ProcessingInstruction for target "😀" and data "x".` in `dom/nodes/Document-createProcessingInstruction-xhtml.xhtml` and `/dom/nodes/Document-createProcessingInstruction-xhtml.xhtml`.

## Validated deviation: pi-upper-plane-target

The [DOM Standard](https://dom.spec.whatwg.org/#dom-document-createprocessinginstruction) uses XML Name validation. The exact subtest is `Should get a ProcessingInstruction for target "󯿿" and data "x".` in `dom/nodes/Document-createProcessingInstruction-xhtml.xhtml` and `/dom/nodes/Document-createProcessingInstruction-xhtml.xhtml`. XML NameStartChar includes U+EFFFF; pinned Chrome 158 rejects it with `InvalidCharacterError` in HTML, XML and XHTML. Browser-env deliberately matches this exact target. The oracle is `harness/dom-wpt/oracles/xml-pi-upper-plane-chrome-158.json`; its collector is `scripts/xml-pi-eff-ff-chrome-control.mjs`. Chrome accepts other supplementary code points, including U+10000. No broader parity is claimed.

## Validated deviation: pi-feminine-target

The [DOM Standard](https://dom.spec.whatwg.org/#dom-document-createprocessinginstruction) uses XML Name validation. The exact subtest is `Should throw an INVALID_CHARACTER_ERR for target "ª" and data "x".` in `dom/nodes/Document-createProcessingInstruction-xhtml.xhtml` and `/dom/nodes/Document-createProcessingInstruction-xhtml.xhtml`. XML NameStartChar excludes U+00AA; pinned Chrome 158 accepts it in HTML, XML and XHTML. Browser-env deliberately matches this exact target. The oracle is `harness/dom-wpt/oracles/xml-pi-feminine-chrome-158.json`; its collector is `scripts/xml-pi-feminine-chrome-control.mjs`. No broader name parity is claimed.

## Ordinal PI target controls

The [DOM method](https://dom.spec.whatwg.org/#dom-document-createprocessinginstruction) uses the [XML Name production](https://www.w3.org/TR/xml/#NT-Name). That grammar excludes U+00AA and U+00BA in both initial and later positions. Pinned Chrome 158 accepts these characters in the exact ASCII-name cases below. Browser-env admits those letters in ASCII names. The bounded controls do not establish parity for every name or general Unicode name parity. The direct oracle is `harness/dom-wpt/oracles/xml-pi-ordinal-chrome-158.json`; its source-pinned collector also checks 420 bounded ASCII/ordinal names in an XHTML window and HTML/XML/XHTML controls, including invalid punctuation. The exact WPT revision and source digest are in the registry.

- `pi-feminine-continuation`: `dom/nodes/Document-createProcessingInstruction-xhtml.xhtml`, `/dom/nodes/Document-createProcessingInstruction-xhtml.xhtml`, subtest `Should throw an INVALID_CHARACTER_ERR for target "Aª" and data "x".`
- `pi-masculine-start`: `dom/nodes/Document-createProcessingInstruction-xhtml.xhtml`, `/dom/nodes/Document-createProcessingInstruction-xhtml.xhtml`, subtest `Should throw an INVALID_CHARACTER_ERR for target "º" and data "x".`
- `pi-masculine-continuation`: `dom/nodes/Document-createProcessingInstruction-xhtml.xhtml`, `/dom/nodes/Document-createProcessingInstruction-xhtml.xhtml`, subtest `Should throw an INVALID_CHARACTER_ERR for target "Aº" and data "x".`

The local candidate exact XHTML WPT report is `docs/evidence/dom-conformance-v0.8.11/xml-pi/ordinal-candidate-wpt.json`; the fresh pinned Chrome row is `docs/evidence/dom-conformance-v0.8.11/xml-pi/ordinal-chrome-wpt-extract.json`. The saved baseline extract `docs/evidence/dom-conformance-v0.8.11/xml-pi/ordinal-baseline-wpt-extract.json` has 45 passes and 4 failures; the candidate has 42 passes and 7 failures because the three ordinal cases now accept like Chrome and fail the XML Name expectation. Chrome has 35 passes and 14 failures. The remaining seven Chrome differences are not covered by this change. The candidate report marks untracked local dependency links, so its binary-to-source identity is a local build claim, not independently certified.

## Seven exact legacy PI names

The [DOM method](https://dom.spec.whatwg.org/#dom-document-createprocessinginstruction) uses the [XML Name production](https://www.w3.org/TR/xml/#NT-Name). It admits each exact target below; pinned Chrome 158 instead throws `InvalidCharacterError` in direct HTML, XML and XHTML controls. Browser-env deliberately matches Chrome for these seven exact names. This is not a general Unicode validation algorithm or a claim about neighboring names. The source-pinned direct oracle is `harness/dom-wpt/oracles/xml-pi-legacy-points-chrome-158.json`. Each identity below refers to source `dom/nodes/Document-createProcessingInstruction-xhtml.xhtml` and variant `/dom/nodes/Document-createProcessingInstruction-xhtml.xhtml`.

- `pi-legacy-connector`: `Should get a ProcessingInstruction for target "A‿" and data "x".`
- `pi-legacy-modifier`: `Should get a ProcessingInstruction for target "ʳA" and data "x".`
- `pi-legacy-hebrew-mark`: `Should get a ProcessingInstruction for target "֑A.B" and data "x".`
- `pi-legacy-devanagari-mark`: `Should get a ProcessingInstruction for target "िA" and data "x".`
- `pi-legacy-enclosing-mark`: `Should get a ProcessingInstruction for target "⃣A" and data "x".`
- `pi-legacy-letter-number`: `Should get a ProcessingInstruction for target "AⅦ" and data "x".`
- `pi-legacy-compatibility`: `Should get a ProcessingInstruction for target "豈" and data "x".`

The local candidate exact XHTML WPT report is `legacy-points-candidate-wpt.json`. Its 49 named results match `ordinal-chrome-wpt-extract.json` exactly: both have 35 passes and 14 failures. The seven added failures are the intentional Chrome-matching deviations above, not WPT passes. The report records untracked local dependency links; its probe-to-source identity is a local build claim, not independently certified.

## Current WPT signature at 6a146a0049

The fresh frozen browser-env report for source claim `6a146a0049feda29de95edc28354e6c486bb53b6` changed the U+FFFD WPT failure text to Chrome's exact message:

```text
Failed to execute 'createProcessingInstruction' on 'Document': The target provided ('�') is not a valid name.
```

Commit `37530a986562c47cb188df1a502201eef88e0725` changed the candidate exception text. The prior signature in `harness/dom-wpt/oracles/deviation-wpt-signatures-d365.json` records `Invalid processing instruction`; it remains historical evidence and is unchanged. The comparator's exact message check rejected the fresh text even though the checked-in direct U+FFFD control still returned `{result: "exception", name: "InvalidCharacterError"}` on the report-matched probe. The rejection was a stale signature, not evidence that the candidate now followed the standard.

The new artifact is `harness/dom-wpt/oracles/deviation-wpt-signatures-6a146a0049.json`, SHA-256 `a66ab1d87a6b2db7eaf4b520c9f12f1bf254702a008a3f2fee09060f1e3de166`. Only the `pi-replacement-character` registry entry uses this pin. The artifact includes the extractor's EventTarget observation, but that registry entry keeps its prior pin. The new artifact records exact candidate and Chrome report hashes, candidate probe hash, Chrome version and executable hash, WPT resource hashes, and extractor hash. It was generated with the unchanged extractor:

```sh
node harness/dom-wpt/extract-deviation-signatures.mjs   /private/tmp/dom-full-6a146a0049/browserEnv-report.json   /private/tmp/dom-full-6a146a0049/chrome-report.json   /private/tmp/deviation-wpt-signatures-6a146a0049.json
cmp /private/tmp/deviation-wpt-signatures-6a146a0049.json   harness/dom-wpt/oracles/deviation-wpt-signatures-6a146a0049.json
```

The full reports remain in the local frozen archive `/private/tmp/dom-full-6a146a0049`; their digests are in the new artifact. No report, direct Chrome oracle, candidate probe, extractor, or matcher was changed. The new pin does not retain classification for the old candidate failure text; replay of the old report needs its historical registry revision.

Replaying the comparison with the frozen `artifacts/wpt_document_probe` yields 386 compared variants, one partially compared variant, and 14 uncomparable variants. The PI variant contributes 35 passing subtests, this one registered deviation, and 13 unclassified Chrome failures. The previous classification discarded that whole variant, so the 35 newly counted passes reflect comparison coverage, not new product behavior. The remaining 13 Chrome failures are still unclassified here; this narrow update does not certify their behavior or all PI targets.

The result stays `chrome-match-spec-deviation-source-claim-unverified`. Direct controls run on the report-matched binary, but the source-to-binary identity is a caller-supplied claim. The WPT subtest still fails the standard. A test covers this fresh exact text, rejects the old text and unrelated text against the new pin, and keeps existing resource, source-claim, status, and direct-control checks.
