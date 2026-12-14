# Direct core adjacent element controls

These are Rust `Tree` API observations, not WPT runs. Two new cases check all
four adjacent element positions, no-mutation refusal for invalid arguments and
document parents, and removal/insertion record order for a moved element.
Rust core reports no exception: Web IDL exceptions remain outside these controls.

The 58-case Rust probe and pinned Chrome 158.0.8127.88 agree on all observed
values. The Rust probe was built offline from commit `b5a39a24`; its executable
SHA-256 was `e677c2f8db576ab6ad6babaf9dfa08e2dea3234dfdd906f40454ebea8c742a5a`.
The Chrome report records the probe, collector and native source hashes. This
binary is not a verified final release build; repeat the comparison after the
final release source and build are fixed.

- `native.json`: `7e9c4dd4fefecde9d30e1d4bb648b198b9c8d5bb8ca03f747a90e40de5deef03`
- `chrome.json`: `c1db274b21c1b0c7576197931f02c1815a72c5871ec816cac58ced46eec774e2`
- `comparison.json`: `6eb4bbf81f3eeea40b6a3ea20a45c8e58433e7398f318eb811259b97a5d58a3d`
