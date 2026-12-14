# Direct core mutation edge observations

These are synchronous Rust `Tree` event-buffer observations, not WPT runs or a
claim about asynchronous MutationObserver delivery. The added cases cover
same-value attribute and CharacterData writes, empty-fragment insertion with
a positive control, and self-insertion mutation records. Chrome uses
`MutationObserver.takeRecords()` on the same targets.

The 35-case Rust probe and pinned Chrome 158.0.8127.88 agree on all observed
values. The Rust probe was built offline from commit `8e9feae4`; its executable
SHA-256 was `7dbdaa4fe8e558b62badaf3030f1a07bb7d6c65169fef970d8631faf454a6025`.
The Chrome report records the probe, collector and native source hashes. This
binary is not a verified final release build; repeat the comparison after the
final release source and build are fixed.

- `native.json`: `81ada26a1aac3b07495e86d11b6bb2b21e24e5ec42d986470c9ea826e1d14c64`
- `chrome.json`: `b5726066c52137215cccb8164f37ea1a1651344182bc49995c7dfc844e5e926f`
- `comparison.json`: `dba88c7f4da69c0c51105dfec3c8caeb513ab5517bef362c30e035466c5ab442`
