# Direct core adjacent text controls

These are Rust `Tree` API observations, not WPT runs. Two new cases check
splitText inside a UTF-16 surrogate pair, mutation record order and sibling
links, plus adjacent text edits with lossless lone-surrogate old values. They
do not test normalize, Web IDL, live ranges or MutationObserver delivery.

The 45-case Rust probe and pinned Chrome 158.0.8127.88 agree on all observed
values. The Rust probe was built offline from commit `02316951`; its executable
SHA-256 was `8a2b1540bb2ccf33bf6ca64d8e5facd0d1a60362578e24fd01cb1170562b3881`.
The Chrome report records the probe, collector and native source hashes. This
binary is not a verified final release build; repeat the comparison after the
final release source and build are fixed.

- `native.json`: `063958578c3cb19b5eacdd049398fbb9fc7328d5f823de39d651cda32ad7756b`
- `chrome.json`: `72f36424ff0065da8f988d2b3f5017756c679897a103b69d4a69a8901d835666`
- `comparison.json`: `5edcc755dc222d580cc53a493d575deeabcef93077cf0fd7d78add86d86f99a7`
