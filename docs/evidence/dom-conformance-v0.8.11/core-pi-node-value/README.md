# Direct core processing instruction nodeValue control

These are Rust `Tree` API observations, not WPT runs. The new case checks a
processing instruction nodeValue update, its target and parent identity, and
the exact lone-surrogate UTF-16 old value in the resulting character-data
record. It also checks that setting an element node value leaves it unchanged.
Web IDL and MutationObserver delivery remain outside these controls.

The 59-case Rust probe and pinned Chrome 158.0.8127.88 agree on all observed
values. The Rust probe was built offline from commit `39ed713a`; its executable
SHA-256 was `b5993126dff75f65f803cafd7bba80ee7ae91cf9b67c1dab2bceebb2c55168c0`.
The Chrome report records the probe, collector and native source hashes. This
binary is not a verified final release build; repeat the comparison after the
final release source and build are fixed.

- `native.json`: `15f76022ddcd9391ff9bb5715ce1ade075b08e2c9e7b7ec806fd53b3284baee7`
- `chrome.json`: `6cda6d1d4ebdbdce54eaf903681e0752471704810848b000d5a3581500c25144`
- `comparison.json`: `3ad31d5ae9767c2065b5ba9331569dd954eba6ec1802fe44433e22197793815d`
