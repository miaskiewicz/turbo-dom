# Direct core ChildNode controls

These are Rust `Tree` API observations, not WPT runs. Six added cases cover
multi-node `before`, `after` and `replaceWith`, detached targets, repeated
nodes, fragment arguments and `replaceChildren` mutation records. They cover
the listed values only; Web IDL and MutationObserver delivery are outside the
Tree API.

The 37-case Rust probe and pinned Chrome 158.0.8127.88 agree on all observed
values. The Rust probe was built offline from commit `89ea99df`; its executable
SHA-256 was `9876ac7f5c42fe6511aa1004288004a221c34cb8e0938a5f05ed8cbd347f8f9c`.
The Chrome report records the probe, collector and native source hashes. This
binary is not a verified final release build; repeat the comparison after the
final release source and build are fixed.

- `native.json`: `1d918784db55bb123c31df3381cac9e62851f417fedbe4659a0e15af1363b7df`
- `chrome.json`: `d767633f0379ade65097c07bc05e88258d5937bf036cbd5d20fb369244335c66`
- `comparison.json`: `ce27edfe162f2d65de2c3c096aaf0455f467424823b67294dec02d651a56c745`
