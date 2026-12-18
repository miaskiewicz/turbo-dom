# Historical regression inputs

These 26 files are byte-exact copies of old release proof inputs still used by
active DOM harness tests. `manifest.json` records their original locations, sizes
and hashes. Copies keep the original assertions, controls, raw rows and notices;
they do not refresh a result or certify current source. Source scripts here are
read as historical evidence, not used as current release runners. Old docs proof
packs remain unchanged so their existing hashes and verifiers keep working.

This directory lets the active tests run without a docs tree. WPT source still
comes from the pinned external checkout. Its notice is retained in
[WPT-LICENSE.md](../../suites/dom-401/WPT-LICENSE.md); upstream file notices stay
with the original checkout and any retained original source text.
