# Direct core adjacent HTML controls

These are Rust `Tree` API observations, not WPT runs. Two new cases check four
adjacent HTML positions, invalid and document-parent no-mutation outcomes, and
lossless UTF-16 fragment insertion with one ordered child-list record. Rust
core reports no exception: Web IDL exceptions remain outside these controls.

The 55-case Rust probe and pinned Chrome 158.0.8127.88 agree on all observed
values. The Rust probe was built offline from commit `293181be`; its executable
SHA-256 was `e577888399095fc32e60679922130664d965fbec41775507184afbe6bbc71d4d`.
The Chrome report records the probe, collector and native source hashes. This
binary is not a verified final release build; repeat the comparison after the
final release source and build are fixed.

- `native.json`: `bb6ebe134bc243bf3949c1479baf85d6492b42ab4d20275c948509f119838791`
- `chrome.json`: `665ae6ba0ad017c3e546727d80f61c6324ba5f9120071d1f824d3bd4d5460fe8`
- `comparison.json`: `3b0fb4089aaae1e95fee5006ebaf9d376e64530d83f950bccb1fde81be0a32d9`
