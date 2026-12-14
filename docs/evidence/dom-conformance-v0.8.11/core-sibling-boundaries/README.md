# Core sibling and parent boundaries

These are direct Rust `Tree` API controls, not WPT. The added case checks first and last children, sibling links, and parent identity before removal, while detached, and after moving nodes. It includes text and comment nodes between elements.

All 56 core observations match Chrome for Testing 158.0.8127.88 (binary SHA-256 `61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`). The pinned collector records source hashes in the Chrome JSON.

The Rust probe was built from commit `4f36a0aee9fc45d089ba2bf6fff1bff7dabc5c8e`, with tracked files clean and only the untracked local handoff file present. Ignored artifacts were not inventoried. Build command:

```sh
source /private/tmp/turbo-surf-v0810-sdk/env.sh
CARGO_TARGET_DIR=/private/tmp/turbo-dom-core-characterdata-target cargo run --offline -p turbo-dom --example dom_native_conformance
```

The built example SHA-256 was `25c151ceeffbb0dda635f85fed214be351a3203b08cda724f6b07c9b251766ce`. This does not identify a final release build.

SHA-256 of saved results:

- `core-sibling-95-chrome.json`: `7ebc518b40ec31d53a2fe3b35322fe3c6157d5986ff87721baf7b841a5fdafda`
- `core-sibling-95-comparison.json`: `a6f5365f2327327c02a178c457d4aab6819e22f38431f135d6a83d964fbe6639`
- `core-sibling-95-native.json`: `dfb31ac541e44272b61666a6a70eeb76292226068a47112da037f7e5c9172924`
