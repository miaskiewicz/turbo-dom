# Direct core mutation edge observations

These are synchronous Rust `Tree` event-buffer observations, not WPT runs or a
claim about asynchronous MutationObserver delivery. The added cases cover
same-value attribute and CharacterData writes, empty-fragment insertion with
a positive control, and self-insertion mutation records. Chrome uses
`MutationObserver.takeRecords()` on the same targets.

The 41-case Rust probe and pinned Chrome 158.0.8127.88 agree on all observed
values. The Rust probe was built offline from commit `177b03d2`; its executable
SHA-256 was `d70f6da78e58b68e20276a7158d388c0a722f2cd4b9a5de8f429073157a5409f`.
The Chrome report records the probe, collector and native source hashes. This
binary is not a verified final release build; repeat the comparison after the
final release source and build are fixed.

- `native.json`: `6c159ce777f6bcb9c4412eadccce21f2d4d19700bbe4243cd9b6da35b4c77234`
- `chrome.json`: `86015070451b63bf565eef9d341dca809db95eac5daacbb85f650be1770c1256`
- `comparison.json`: `5da236349f1d20f04fd1d59621cdda2a7675011de2241d678a4447f4ca55d56b`
