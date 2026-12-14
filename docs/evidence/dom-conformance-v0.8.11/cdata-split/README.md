# CDATA split Chrome control

Chrome 158.0.8127.88 returns CDATASection nodes for both attached and detached
CDATA splits. The checked control also records UTF-16 code units, parent links,
and character-data/child-list record order. Rust core and browser-env now use
the same node-type-preserving split path. The npm runtime already produced the
same node types and units in a direct check.

The static Chrome result is in `crates/turbo-dom-browser-env/src/cdata_split_chrome158.json`.
The Rust regression checks both the exact probe and collector hashes before
comparing browser-env output. To recapture, run:

```sh
node harness/dom-wpt/oracles/cdata-split-chrome.mjs --chrome /path/to/pinned/chrome --out /tmp/cdata-control.json
```

This is a focused direct control, not a WPT result. Repeat with a fresh,
source-identified final Rust build before release.
