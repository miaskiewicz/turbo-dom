# Input adoption and activation

Issue #681 is fixed. Native input indeterminate flags move with the handle map
when a node or subtree changes documents. The old document loses its flags;
the target receives them and invalidates style state. Same-document moves keep
their existing state. The original failing radio regression now passes.

A fresh pinned Chrome 158 control covers 30 combinations of input type, flag,
adoption method, foreign realm and round trip. Native checks run in both
profiles with ordinary and restored snapshot contexts. Private units check
missing documents, empty state, unselected flags and retirement.

Four original pinned HTML WPT sources add 16 subtests. Pinned Chrome, native
Chrome/strict, and npm native/WASM Chrome/strict all pass 16. Original bytes and
assertions stay unchanged. These counts stay outside the DOM-only inventory.

The first npm run exposed five real checkbox failures under #676. npm now owns
indeterminate state privately, retains it on adoption and clone/import, clears
it before checkbox click listeners, and restores it on cancellation. Genuine
activation input/change events use the existing private trusted dispatcher;
guest dispatch remains untrusted. Click/input composed flags are preserved.
Six scoped npm tests check state, copies, brands, cancellation and trust.
This is partial #676 progress, not closure of that broad issue.

Issue #680 stays open on v0.9.0. The original failing termination regression
remains ignored and visible. See TERMINATION-BOUNDARY.md and the raw traces;
no fake success, new guest frame or V8 fork change was made.

The source receipt records scoped tests and tool limits. No full browser
coverage measurement or unmeasured 100% branch claim is made here. The normal
npm pre-commit gate is retained separately after it completes.
