# Bounded Rust core normalization

This evidence covers `Tree::try_normalize_bounded`, a Rust core helper with
caller-selected node and UTF-16 limits. It returns an error before mutation
when a limit is exceeded. It does not expose a Web IDL method or implement live
Range updates. These are direct controls, not WPT runs. Its work and mutation
old-value storage can be quadratic within the caller's bounds.

Four Rust tests cover ordered mutations, empty and adjacent text, nested trees,
unpaired surrogates, CDATA boundaries, refusal without changes, idempotency and
a 1,000-level tree. The 57 Rust tree unit tests passed offline from commit
`415ea865`; the test executable SHA-256 was
`e3b5edf32283faecd349b71c69cdef49f12e39daebf53337ded1c984466eaee6`.
This executable is not a verified final release build; repeat tests after the
final release source and build are fixed.

The pinned Chrome 158.0.8127.88 control independently checks HTML and XML
normalization results and the same record order. `chrome.json` SHA-256 is
`12ed8492c297af31c2186a8b71b44ae30c40414c5005097afebdebc4b0695c81`.
Its metadata records the exact control, collector and browser hashes.
