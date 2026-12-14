# Core element namespace controls

These are direct Rust `Tree` API cases, not WPT. They cover element namespace metadata across moves and preservation of lone UTF-16 units. `Tree` has no public ancestor namespace lookup API; that remains browser binding scope. For the internal qualified name, the Chrome control projects prefix and local name; it separately compares observable `tagName`.

All 53 core observations match Chrome for Testing 158.0.8127.88 (binary SHA-256 `61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`). The pinned collector records source hashes in the Chrome JSON.

The Rust probe was built from commit `40b8b2acf3d8291f8c1bab44cda8be150011c7ca`, with tracked files clean and only the untracked local handoff file present. Ignored artifacts were not inventoried. Build command:

```sh
source /private/tmp/turbo-surf-v0810-sdk/env.sh
CARGO_TARGET_DIR=/private/tmp/turbo-dom-core-characterdata-target cargo run --offline -p turbo-dom --example dom_native_conformance
```

The built example SHA-256 was `9b2e4ed24bd07bdb1cd9d747ff2f8d8ef6418d700508b1193e8df30f7f11d25d`. This does not identify a final release build.

SHA-256 of saved results:

- `core-element-ns-74-chrome.json`: `67f874d72a95a491373e15c50a86d40673e119c3d5327389eea7b9229ea7143f`
- `core-element-ns-74-comparison.json`: `a9f82f34bc83467bc2f8e75ae44707835bf8b7c6afd90044fdb714d55955793d`
- `core-element-ns-74-native.json`: `58a2440dd0f74ed80b92bb2474659112a92dc385f2ef1a8b1518ad91b76600ff`
