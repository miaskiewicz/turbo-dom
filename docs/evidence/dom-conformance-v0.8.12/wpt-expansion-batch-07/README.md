# WPT expansion batch 07 (handoff-wpt-expansion-plan)

Pinned WPT revision `e4262470e942d456c363f674c6b5eec749845aca`. Pinned Chrome 158 binary
SHA-256 `61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97` (version 158.0.8127.88).

PLAN status: `SOURCE-ONLY FUTURE EXPANSION PLAN; not final release handoff until parent merges current3`.
`PLAN.selection.executed` is `false`, `PLAN.noRuntimeOrChromeCapture` is `true`,
`PLAN.noFeatureImplementation` is `true`, and
`PLAN.resourceClosure.fullTransitiveAndDynamicClosureSealed` is `false`.
`PLAN.executionController.status` is "new reviewed scoped expansion selector/controller required;
no feature/runner edits made".

## URLs in batch 7

| URL | File kind | MIME |
|---|---|---|
| `/dom/nodes/Element-firstElementChild-entity.svg` | svg | image/svg+xml |
| `/dom/nodes/Element-firstElementChild-svg.svg` | svg | image/svg+xml |
| `/dom/nodes/Element-lastElementChild-svg.svg` | svg | image/svg+xml |
| `/dom/nodes/Element-nextElementSibling-svg.svg` | svg | image/svg+xml |
| `/dom/nodes/Element-previousElementSibling-svg.svg` | svg | image/svg+xml |
| `/dom/nodes/Element-siblingElement-null-svg.svg` | svg | image/svg+xml |
| `/dom/nodes/MutationObserver-xml-parser.xhtml` | xhtml | application/xhtml+xml |
| `/dom/nodes/ProcessingInstruction-escapes-1.xhtml` | xhtml | application/xhtml+xml |

## Four-lane npm status

Every `.svg` and `.xhtml` URL in batch 7 is UNSUPPORTED on each of the four npm lanes
(`native/spec`, `native/chrome-158`, `wasm/spec`, `wasm/chrome-158`). The reason is
load-bearing and the same for every row:

> `src/runtime/index.mjs:createEnvironment` builds a document by handing HTML source
> to `turbo-dom-parser` (native addon or wasm). The parser is html5ever only; it has
> no `application/xhtml+xml`, `image/svg+xml` or XML document-type route. The saxes-based
> host under `harness/dom-wpt/npm-xml-host.mjs` documents its own limit —
> *"This host deliberately admits only a bare html doctype; it does not measure XML
> parser parity"* — and `PLAN.variants[*].prerequisites` explicitly reject it:
> *"SAXES adapter gets no parser credit."*

No npm lane is left ambiguous: the absence of a real XML/XHTML/SVG document parser in
`src/runtime/` is independent of the parser-mode and profile flags. The WASM lane may
not ship this per the parent handoff; this evidence confirms that the native lane
does not either.

## Rust (browser-env V8) lane

`crates/turbo-dom-browser-env::parse_xml_document_units` already parses
`application/xml`, `application/xhtml+xml`, `image/svg+xml` and `text/xml` sources
through `crates/turbo-dom/src/rtdom/xml_documents.rs` (xml-rs backed), including
DOCTYPE internal subsets and entity expansion. The adapter is present; however, no
WPT expansion controller in `harness/` wires PLAN batches' embedded `testharness.js`
through it and records per-row outcomes, and `PLAN.executionController` forbids
runner edits in this plan. All eight URLs are therefore UNSUPPORTED on the Rust
lane for batch 7 execution purposes; the capability itself remains documented.

## Chrome 158 oracle

The pinned Chrome 158 binary is present in
`.evidence/release-0.8.12/chrome158/…` (SHA-256 above). No oracle rows are captured
in this packet because `PLAN.noRuntimeOrChromeCapture` is `true` and no scoped
batch-07 playwright probe is registered in `scripts/agent/chrome-oracle-probes.json`;
adding one would require the forbidden runner edit. The handoff action is
documented in the per-URL `chrome158Oracle.futureAction` fields.

## Gate evidence

Local gates attached to this packet (see `.evidence/release-0.8.12/wpt-expansion/batch-07/gates.json`):

- `cargo clippy -p turbo-dom -p turbo-dom-parser -p turbo-dom-layout -p turbo-dom-raster --all-targets -- -D warnings`
- `cc-check --max 9` over Rust (`npm run complexity:rust`)
- `cargo test -p turbo-dom-layout --lib` unchanged (no production edit performed)
- `scripts/agent/chrome-oracle-pin.json` hash still matches the live `chrome158` binary

No production source, no runner source, no PLAN file is edited in this packet.
No feature is added, no Chrome capture is made, no oracle probe is registered.
`newDomExpansionCredit` is 0; batch 7 remains PLAN-ONLY until the preceding
PLAN gates land.

## Attribution

This packet retains PLAN-visible evidence for future scoped execution. It does
not relabel any prior frozen WPT batch (#1–#35) and does not touch frozen 401
variants or current-source triage packets.

Co-Authored-By: Claude Opus 4.7 <noreply@anthropic.com>
