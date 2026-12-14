# Direct core CDATA split control

These are direct Rust `Tree` observations, not WPT runs. The added case checks
attached and detached CDATA split node types, UTF-16 units, sibling placement,
and character-data/child-list record order. Chrome creates the CDATA nodes in
an XML document; the Rust case uses the core tree API. This does not test XML
parsing, Web IDL exceptions or MutationObserver delivery.

All 61 Rust observations match pinned Chrome 158.0.8127.88. The Rust probe was
built from commit `95bc7306e4a7c8f6c0261a0a363cf35dc9b92fb7` with tracked files
clean; only an untracked local handoff existed. Ignored artifacts were not
inventoried. Build command:

```sh
source /private/tmp/turbo-surf-v0810-sdk/env.sh
CARGO_TARGET_DIR=/private/tmp/codex-cdata-core cargo run --offline -p turbo-dom --example dom_native_conformance
```

The executable SHA-256 was
`81b9d9920862b43149372ce7076c2f55be06bb72079b5cdceffe08f075000e6b`.
This is not a verified final release build; repeat after release source is fixed.
The Chrome report records the pinned executable and source hashes.

- `native.json`: `11ffe37bbbaa0cc36c055d36ef4f6f5417ec0ad2c1bbb365679128d4d96af276`
- `chrome.json`: `b2d03bb287b652e10ace861d1c56c9d3a4bc29c34efa3a8b856a0a08168fe3f8`
- `comparison.json`: `c5b376e56ca9056ec8738b424cc183bc0e72f59ad99eda1d1a990b2243fba794`
