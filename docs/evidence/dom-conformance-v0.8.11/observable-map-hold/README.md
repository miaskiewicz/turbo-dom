# Observable map subscriber assertion hold

The frozen `dom/observable/tentative/observable-map.any.js` mapper-error subtest asserts teardown and subscriber state inside a source subscriber. A broken test-only Observable stub never runs teardown and swallows subscriber exceptions, yet the outer result array still matches. Both local adapters report that subtest as passing. Other subtests fail under this broken stub and do not prove this subtest's assertion ran.

The saved prefix is a negative control and is not product code. The WPT source was unchanged after this prefix. Source SHA-256: `da0b81ddcdf6be7ca772013b6d3e3f98b3e2b00edd40c9eb58e8c3718b0a4a67`; WPT revision `e4262470e942d456c363f674c6b5eec749845aca`. Both local routes and old local reports are held until subscriber assertion reporting is proven; Chrome remains reviewed. The native diagnostic probe SHA-256 was `d8d94ec00e8e89827178356f5cf19ca8c2f92f23e7621b46f74e81dda3b41f47`, with unverified source. This is not a final release result.

SHA-256:

- `observable-map-broken-native.json`: `e73b96ae8681b50fdae2044b284da9b4db6dcbd2972c4e08ec170005881a877a`
- `observable-map-broken-npm.json`: `6bfa1b824348b3fc7aaba7acfb1021de404c762d7dc39f2fa98bfd289ea16d1b`
- `observable-map-broken-prefix.js`: `674ebafddbf5e2e9d3cd07248aa7c986dc9139af4514bd9d24cb3784c1a5dc61`
