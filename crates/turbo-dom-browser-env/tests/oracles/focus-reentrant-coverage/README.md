# Reentrant mutation control

This separately recorded 24-case Chrome Stable fixture checks public blur-listener
removal, reparenting, adoption, reference movement and cycle rejection. Each case
compares the complete returned observation, including exception name/message,
node identity through recorded labels, owner, connectivity, children, and recovery
focus followed by removal without an active focus residue.

The recording collector validates fresh official desktop Stable metadata, the
reviewed executable hash and runtime browser/V8 identity before recording. The
Rust test also verifies the source and receipt hashes. Existing focus and selector
fixtures are unchanged.

This is scoped evidence, not general insertion parity. A broader diagnostic found
separate appendChild error-prefix and replaceChild/replaceChildren continuation
failures; multi-node conversion also exposed independent continuation/ownership
failures. Those failed observations were handed to the implementation owner before
this scoped test was committed; they are not classified as unsupported or passing.
The unmodified full diagnostic receipts and leaf maps are retained at
/private/tmp/focus-selector-coverage-final/DIAGNOSTIC-{33,36}-MAP.json and the
corresponding diagnostic-33/diagnostic-36 directories.
