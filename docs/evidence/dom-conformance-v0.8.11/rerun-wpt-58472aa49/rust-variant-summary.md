# Rust WPT variant summary

The frozen run covers 401 variants at source `58472aa49693b454fe9426f339bc5ae14bae9c8f`. This summary is derived from the archived reports by `rust-variant-summary.mjs`; run `node docs/evidence/dom-conformance-v0.8.11/rerun-wpt-58472aa49/rust-variant-summary.mjs` and compare its output with `rust-variant-summary.json`. The generator validates the five compressed input hashes and the shared selection. It does not certify host fidelity or binary provenance.

A **raw zero-failure variant** is nonempty, complete and has only passing candidate subtests. The current report has 385 zero-failure variants and 16 with failures. The previous d365 report has 374 zero-failure variants, 26 with failures and one empty timeout. These counts do not compare behavior with Chrome.

The previously reported **371 matching variants** is a different measure: 291 ordinary plus 80 provisional variants fully matched in the prior Chrome comparison. The original d365 comparator output is archived as `browserenv-vs-chrome-d365.json.gz`; its uncompressed SHA-256 is `6dcefbda93c7ac391f25954132972ae0eea62d3086f5e6ee8d58119ce4bdedfb`. The current comparison has 295 ordinary plus 90 provisional matched variants, one provisional-failure variant, one partially compared variant and 14 uncomparable variants. The new total of 385 matched variants happens to equal the raw zero-failure count; they are not the same metric.

| Raw route | Variants | Zero-failure | Failing | Failed subtests |
| --- | ---: | ---: | ---: | ---: |
| virtual-clock | 14 | 13 | 1 | 1 |
| window-host | 33 | 32 | 1 | 8 |
| ordinary | 307 | 297 | 10 | 37 |
| classic-host | 35 | 31 | 4 | 253 |
| precreated-load | 12 | 12 | 0 | 0 |

The sole failure among *compared provisional subtests* is `Mutation observers are notified in the order they were created` in `/dom/nodes/MutationObserver-callback-order.window.html`. It runs under a bounded virtual clock and remains provisional. The larger raw classic/window failure counts above include cases in uncomparable variants; they are not classified as product failures by the comparator.

The partially compared XHTML processing-instruction variant has one `pi-replacement-character` result classified as a Chrome/spec match with source-to-binary claim unverified. Its other 13 Chrome-failing subtests are unclassified: the Rust candidate passes 10 and fails three. Equal status alone does not establish a matching behavior or deviation. The exact names are in the JSON.

The following 14 variants are uncomparable because a Chrome test failed or was duplicated:

- `/dom/collections/HTMLCollection-as-prototype.html`
- `/dom/events/Event-dispatch-click.tentative.html`
- `/dom/events/Event-dispatch-order-at-target.html`
- `/dom/events/EventListener-handleEvent-not-callable-after-caught-exception.html`
- `/dom/historical.html`
- `/dom/lists/DOMTokenList-coverage-for-attributes.html`
- `/dom/nodes/Document-cloneNode-base-url-xml.window.html`
- `/dom/nodes/Document-createProcessingInstruction.html`
- `/dom/nodes/DOMImplementation-createDocument.html`
- `/dom/nodes/Element-setAttributeNodeNS.html`
- `/dom/nodes/processing-instruction-attributes-clone-and-range.html`
- `/dom/nodes/processing-instruction-attributes-greater-than.html`
- `/dom/nodes/processing-instruction-attributes.html`
- `/dom/nodes/querySelector-mixed-case.html`

The historical comparator output does not embed input hashes; its link to the prior reports follows the retained run record. The comparator keeps virtual-clock, window, classic, load and frame host categories provisional. A zero-failure result does not certify their fidelity. The build claim is caller-supplied; generated inputs were fingerprinted, not independently regenerated.
