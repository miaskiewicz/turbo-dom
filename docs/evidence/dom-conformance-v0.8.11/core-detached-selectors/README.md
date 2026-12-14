# Direct core detached selector observations

These are direct Rust Tree API probes, not WPT runs. The new cases cover
scoped queries on detached subtrees, `matches` and `closest`, reordering,
grouped-selector order and static result identity. Tree has no public
`cloneNode` API; cloning is outside this direct-core probe.

All 47 direct core actuals match pinned Chrome 158.0.8127.88. The Rust probe
was built from commit `d4b87ec19c6aa9ea2f698968ecae6c9a1f95aa5c` with tracked files clean and one untracked
handoff file (`INITEVENT-AUDIT-HANDOFF.local.md`). Ignored build artifacts were
not inventoried. The command was:

```sh
source /private/tmp/turbo-surf-v0810-sdk/env.sh
CARGO_TARGET_DIR=/private/tmp/turbo-dom-core-characterdata-target cargo run --offline -p turbo-dom --example dom_native_conformance
```

The executable SHA-256 was `1622bfcaa5eba64c3c10a8a1438fe2585ddd79e2fe0f2eeafcb41602689ab89a`. Its identity with the final release
build is not established. The Chrome result records collector and source hashes.

- `native.json`: `001868874e310426aab8d02b6d3e54dc972727fc52a8b828e46c166ec84d738b`
- `chrome.json`: `d85ee55c6f6c1f5553f06edbc099c9e5d52a6da977739fce5a0eceb8b9cdd1c5`
- `comparison.json`: `f925704330e9846d666909246ec1e4f689554f849e3f54d7b718692e8ed0c8c0`
