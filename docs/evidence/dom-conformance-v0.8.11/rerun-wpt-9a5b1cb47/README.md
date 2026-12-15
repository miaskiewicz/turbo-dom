# Frozen 401 WPT run: 9a5b1cb47

These are raw reports and journals from the frozen source commit `9a5b1cb478e40b7f1f846b4d016c2667bd861d15` and WPT revision `e4262470e942d456c363f674c6b5eec749845aca`. The frozen selection has 401 variants and SHA-256 `2a3bf3127e6f7b9f613343575af7e1a3c84dcf49a84ec6f905dbd7c4712722c3`. Preflight found all routes ready; that does not certify host fidelity. Preflight lists 145 known provisional npm routes and 95 browser-env routes. No known adaptation does not prove fidelity.

Each original battery has 400 complete variants and one timeout. The timeouts remain unchanged in both report and journal:

- npm: `dom/nodes/Document-createProcessingInstruction-xhtml.xhtml`.
- browser-env: `dom/nodes/Element-removeAttribute.html`.
- Chrome: `dom/nodes/name-validation.html`.

All three journals contain a header, 401 indexed variant records, and a final totals record. Each record and totals object was checked against its report. Isolated retries are under `diagnostics/` only; they do not replace the original outcomes. The npm retry completed with 48 provisional passes and one failure; the browser-env retry completed with two passes; the Chrome retry completed with five passes. These are separate runs and do not establish why the battery timed out.

`hashes.json` lists the original machine-local path and SHA-256 for each archived file, including the uncompressed hash for gzip files. The build claim is caller-supplied. Its provenance records generated/local Cargo inputs as hashed but not independently verified upstream; npm transitive dependencies, platform and toolchain support files, environment, and incremental intermediates were not fully hashed. Artifacts remain machine-local at the paths in the claim. These limits prevent a full build-input or host certification claim.
