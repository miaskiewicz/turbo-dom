# Shared npm XML parser evidence

The npm native and WASM parser bindings use the same XML tree builder as browser-env. `parseXml` emits flat records, which npm materializes into an `XMLDocument`. An injected binding without `parseXml` throws `NotSupportedError` for XML MIME types instead of silently parsing XML as HTML. HTML parsing stays on its existing path. XHTML template descendants belong to the inert template document; XML PI, CDATA, namespace, doctype and parser-error records are preserved.

## Controls

`npm-xml-chrome.cjs` and `npm-xml-chrome.json` are the pinned Chrome 158.0.8127.88 control; SHA-256 values are `e7c21f33d414835b4b3565c492f83c4f752ae86f925e6f539cb6c19551ca129d` and `178859d0f99e0a16f412eb8fe4de730b8a766014b157cb6e3a421b72ea6b961f` respectively. The Chrome executable SHA-256 is `61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`. Other pinned controls in this directory cover XML declarations, clones, empty elements, script/NBSP escaping and lone surrogates. The MIME conversion collector SHA-256 is `cc95156abe4a2f333be842ac04052fa88725c0aa97e3afb789a1bf3d4e585410` and its result is `13151e61ae0925d8b3a17508e1dd72ca52692bd39c0ab9a74b0c114dc766b73a`. Collector paths name the local Playwright and Chrome executables used.

Run the real binding comparison with `TURBO_DOM_XML_NATIVE_BINDING=/path/to/parser.node TURBO_DOM_XML_WASM_BINDING=/path/to/turbo_dom_parser.js node --test test/xml-real-bindings.test.mjs`. Set `TURBO_DOM_XML_WEB_BINDING` and `TURBO_DOM_XML_WEB_BYTES` as well to include the web-target WASM glue. It checks the bindings against the pinned Chrome control, including namespaces, PI, CDATA, template ownership and malformed XML. Mock-binding tests additionally check MIME conversion, old injected bindings and hostile prototype setters. Browser XML tests passed 12/12 with `host-internals`; Rust bridge tests passed 3/3.

The six `npm-shared-xml-final-*.json` files are provisional local WPT reports for the three exact processing-instruction fixtures. Native and WASM subtest names and statuses match each other. Relative to the saved pinned Chrome run, the paired Chrome-pass/npm-fail counts are 137 for `processing-instruction-attributes.html`, 24 for `processing-instruction-attributes-clone-and-range.html`, and 0 for `processing-instruction-attributes-greater-than.html`. The remaining failures are HTML processing-instruction parser gaps. Chrome also fails some WPT spec assertions, which are not counted as npm regressions. These reports do not certify a full battery.

Report SHA-256 values:

| Report | SHA-256 |
| --- | --- |
| `npm-shared-xml-final-pi-native.json` | `5750bfcf9a5bb266af586fc0e664aa66c1c39ba7dbcac3bd87c21083fbb3833e` |
| `npm-shared-xml-final-pi-wasm.json` | `d4b858a2eba3de512bff8ada8364162f3df30c9e58f4113ae9404cd9c349595a` |
| `npm-shared-xml-final-clone-native.json` | `0803e37ba97e30b7582f5de62853520acc3114749b31c1454fd03e969795413a` |
| `npm-shared-xml-final-clone-wasm.json` | `e50d917f1ecc5ea5dbba3c7a58ae0b5fc80da72394ce9d28a237fdfb1d0159ed` |
| `npm-shared-xml-final-greater-native.json` | `3d6530def76597deb5201391f19d86dd754f95265caa9212a9032031421355e2` |
| `npm-shared-xml-final-greater-wasm.json` | `418f3ca9384ef5e19522db2d557aa82a686f565f0cf8314808ba08fa02f60c57` |

## Build and size provenance

Exploratory builds used source base `b652f9068b6e4744bb4fa1297d7e5ca51fa41f9d` with an uncommitted XML diff. Native, combined and Node-target WASM artifacts were built before the final Rust formatting and Clippy edits; the web-target artifact was built afterward. The XML builder SHA-256 at build time was `8d582da01c254eb6aa9be580ddad4b747d536a2317e227817227cbb809596bbc`; bridge SHA-256 `715fcb08d852ae6b10c2f7cb2666545ac44e161ea181639ce8a327c711131abc`; Tree source SHA-256 `50e19cae3d77001c477988e255137d562855d2646d5b6c8e88d1eddac2724337`. Native addon SHA-256 `c9c55e70e5bf16bdfe636de5c13d92c8068c48af5740b469e9a256dfb089fa96`; combined parser/CSS addon `602a741f473e6e6dbd9478e270dfb726d22b1780411746519b8cf653bdb8a3f2`; Node-target WASM `a8a55da3690fb1aee2ea38afe133adaea52f236c8132ed5c27cbc5da44111fc8`; web-target WASM `ddffcc5553b2e0e3022a30ca8a038a1b9742f3984cb126249bbb4b7fbb57889b`. Commands were `cargo build --offline --release -p turbo-dom-parser`, the same command with `--features css-backend`, and `wasm-pack build --target nodejs --out-dir <dir> --no-default-features --features wasm-bind`, using `/private/tmp/turbo-dom-wpt-target` as `CARGO_TARGET_DIR`. These artifacts predate the final commit and do not prove final release provenance; rebuild on final source.

With the same wasm-pack release flags and clean base, the baseline WASM was 745,715 bytes (256,913 gzip) and the XML build 1,038,494 bytes (365,431 gzip): +292,779 raw / +108,518 gzip. The first implementation was 1,202,694 bytes; constructing an empty XML tree directly avoided a redundant HTML parse and saved 164,200 bytes. This is a package-size comparison, not a startup or end-to-end benchmark.

Remaining gaps include the HTML PI parsing path, XML serialization namespace fixup for detached subtrees and complete doctype fidelity, npm `HTMLDocument` realm identity, old injected parsers without `parseXml`, and any backend behavior not covered by these focused controls. The frozen WPT hosts remain provisional.
