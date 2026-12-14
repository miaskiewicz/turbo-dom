# Direct core mutation records

These are synchronous Rust `Tree` event-buffer observations, not WPT runs or a
claim about asynchronous MutationObserver delivery. The three added cases cover
fragment insertion batches and sibling context, attribute old values, and
CharacterData old values. Chrome uses `MutationObserver.takeRecords()` on the
same targets as the control.

The 31-case Rust probe and pinned Chrome 158.0.8127.88 agree on every observed
value. The Rust probe was built offline from commit `2b955936`; its executable
SHA-256 was `8c9ff52246d0725ce5846ef5fb71e6ead3ab936b8bd0f8708c7e9834acc73db4`.
The Chrome report records the probe, collector and native source hashes. This
binary is not a verified final release build; repeat the comparison after the
final release source and build are fixed.

- `native.json`: `9a1bccad6e118c26e2e5e472d00d6999656a1e5cea6fa7586ff14bb5ff938ba4`
- `chrome.json`: `881d87eab7fbd5eff7a69b8e5a453b237d2d269a0fad9ae4ce4e23ebca7a5ad3`
- `comparison.json`: `c3e980839741f60a84b8f7b8caaee34d739be55e35edadab31b1945363ea1e97`
