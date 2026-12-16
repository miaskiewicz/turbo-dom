# npm legacy Document XML properties

Current DOM omits `xmlEncoding`, `xmlStandalone` and `xmlVersion`. Pinned Chrome 158 retains them. Chrome-mode Document prototypes expose the recorded accessors; spec-mode prototypes omit them. State belongs to the genuine Document, and parsed XML declaration values are retained privately. The canonical npm `Document` export uses the default Chrome behavior. Each spec realm receives a private filtered prototype template so a Chrome realm cannot leak these properties into it.

The independent [Chrome control](../document-xml-properties-control/README.md) records the descriptor shape, HTML, XML and parsed-declaration values, brand checks and setter results. The npm regression test compares its full recorded result against that control. A replaced global TypeError and invalid receivers are tested separately.

The original pinned `dom/historical.html` and its resource closure were replayed in both npm modes. The three historical assertions now fail in Chrome mode as they do in Chrome; all 80 named statuses match the retained Chrome report. Strict-mode statuses remain unchanged. `summary.json` records every changed status; `raw-proof.json.gz` contains worker results, resource hashes, actual mode receipts and build log. `manifest.json` hashes the archive entries. These are targeted local results, not full battery or adapter certification.

Run `run-targeted.mjs REPO WPT NEW_OUTPUT_DIR` with the pinned WPT checkout and local parser addon to repeat the original-source comparison. Chrome-mode status changes are accepted only when they agree with the retained pinned Chrome result.

Additional pinned controls check 50 clone and setter-sequence rows. The regression checks compare XML property values, content types and setter outcomes; the runtime matches those measured fields. They do not claim every control field matches: existing HTMLDocument constructor-name and HTML-brand differences remain visible in the raw controls. On HTML documents Chrome changes `contentType` to `text/xml` while `xmlStandalone` is true and restores `text/html` when it is false; clones copy the MIME value while their legacy XML state resets.
