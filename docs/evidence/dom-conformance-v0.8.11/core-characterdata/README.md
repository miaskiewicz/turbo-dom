# Direct core CharacterData observations

These are direct Rust Tree API probes, not WPT runs. The three new cases cover
UTF-16 substring boundaries, attached and detached split edges, and replacement
at the start, end and with a count past the end. Offset validation and DOM
exceptions belong to callers and are not measured here.

The 23-case core probe and Chrome 158.0.8127.88 agree on all actual values.
The Rust example was rebuilt after rebasing from the checked-out source; its executable
SHA-256 was `421d537b0c9d83ff32d59409622b353e53cf46aa8f6d37efe675501979ad6451`.
The Chrome result records source and collector hashes. The Rust executable's
identity with a final release build is not established.

- `native.json`: `4a3527e69b820184278d9eeef9e9d281b889f4925758ab15f5cc869e47694a29`
- `chrome.json`: `4b5aa79da325fdcb213bf5c5ed9072a00dc592c570feb9561a03c51595bfa928`
- `comparison.json`: `bebc7d3c0131a64d9ae321a5b1130c804a1ac585d9e9eac5699531e8b7bbf337`

The previous collector evaluated UTF-8 bytes as Latin-1, corrupting non-ASCII
literals. The corrected collector decodes UTF-8 first. Its source hash differs,
so the comparator rejects older collector evidence instead of treating it as
current.
