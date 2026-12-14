# Direct core textContent observations

These are Rust `Tree` API observations, not WPT runs. The added cases cover
nested text while excluding comments and processing instructions, template
content isolation, nonempty replacement and detached subtree identity, and
text/comment node identity when their textContent changes.

The 51-case Rust probe and pinned Chrome 158.0.8127.88 agree on all observed
values. The Rust probe was built offline from commit `2e03dba8`, with tracked files clean
and one untracked handoff file. Ignored build artifacts were not inventoried.
The command was `cargo build --offline -p turbo-dom --example dom_native_conformance
--target-dir /private/tmp/codex-native-core-text`. Its executable SHA-256 was `a8a9ab134218229c290878a979ba9e2e0b42d3da6140f578659aa3ebcbc52e12`.
The Chrome report records the probe, collector and native source hashes. This
binary is not a verified final release build; repeat the comparison after the
final release source and build are fixed.

- `native.json`: `d78d1e3856f627fb4d14a74fc86b62187025d36ae3bc36cbf1d39ed5cbcc1ede`
- `chrome.json`: `3863ca04a0919976155ce412f57851fbb47fb3519e7020b3218cb34d6e862b65`
- `comparison.json`: `49204921252417bfd6d5aa3a491e3bf0044ca40c80f86786d33da52101d7bd27`
