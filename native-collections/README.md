# Optional genuine HTMLCollection host

The API2 addon uses the matching Node public V8 API. It does not use a forked V8 SDK or read private V8 frames. Each instance privately owns its dispatcher; cached templates retain only a token. Old API1 payloads are refused.

This qualified prototype supports only Node26.11.0 / V8 14.6.202.34-node.37 / ABI147, macOS arm64, pointer compression0 and sandbox0. `getCollectionHostSupport()` reports the exact scope. Other platforms, runtime builds, absent payloads and disabled addons use the existing JS path by default.

`collectionBackend:'auto'` is the environment default. It uses this payload only with the selected built-in native parser. Explicit WASM and injected parser paths stay JS and never load this addon automatically. `collectionBackend:'js'` forces the fallback; `native` explicitly requires the supported payload. The setting is per configured document. NodeList, NamedNodeMap and unconfigured inert documents are unchanged. Existing collection identity is retained across adoption/reset.

Build in a checkout with `node scripts/agent/build-collection-host.mjs --headers /matching/include/node --out /fresh/path/collection-host.node-v147.darwin-arm64.node`. The local builder uses no network, refuses overwrites and records source, compiler, headers, runtime and binary hashes. Copy the produced binary and its `.json` receipt beside this README. Package files include these optional artifacts when present; no installer downloads or compiles them.

The native bridge supplies real indexed/named property semantics. Both current Web IDL and recorded Chrome policies are tested. The existing JS DOM model supplies live contents; no complete browser DOM, arbitrary tamper resistance, cross-platform or cross-worker transfer parity is claimed. See the bounded evidence under `docs/evidence/dom-conformance-v0.8.11/npm-native-collections/`.
