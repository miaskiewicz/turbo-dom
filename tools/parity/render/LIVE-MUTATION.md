# V8-mutated native live geometry control (prepared)

`live-mutation-input.json` and `live-mutation-probe.js` are the shared source of
six sequential phases. `chrome-live-mutation.mjs` records fresh Chrome Stable
rectangles and screenshots into a new directory, with hashes for its source,
probe, input, binary, screenshots and runtime identity. Explicitly recheck the
official desktop Stable channel before recording; use the process-local network
boundary, reviewed Chrome binary and an explicit Playwright Core module. The
collector's route aborts page requests but cannot itself guarantee browser egress
isolation. A Chrome 158 capture and local native comparison are documented in
[`chrome158-v8-live-mutation.md`](../evidence/chrome158-v8-live-mutation.md).

```sh
PLAYWRIGHT_CORE=/path/to/playwright-core node tools/parity/render/chrome-live-mutation.mjs \
  --chrome /path/to/pinned/stable/chrome --out /new/private/evidence/directory
cargo +stable run --locked --offline -p turbo-dom-browser-env --features host-internals \
  --example v8_live_mutation -- /new/private/evidence/directory
```

The native example executes the identical guest JS in the real V8 isolate,
reads its actual rtdom Tree under `host_internals::with_tree`, and computes
native `live::capture` / `live::snapshot` box geometry directly. It checks tree
and CSSOM/live revisions for change during each capture, verifies source and
screenshot hashes, compares 24 coordinates at <=0.01 CSS pixels, and has
geometry-changing plus unchanged controls against stale output. It prints each
phase, document identity, revisions and result. Native capture has its normal
source and declaration budgets; none are relaxed.

Scope is a single light-DOM document with inline styles and text-free boxes. It
does not serialize the live Tree. It does not test shadow DOM, external styles,
network, consumer embeddings, pixel rendering or full browser visual parity;
the Chrome screenshot hashes identify phase artifacts only. The producer's
public raster API currently takes HTML rather than `LayoutSnapshot`, so a real
live-tree pixel gate needs a separate reviewed host API. Existing Chrome 156/158
controls and negative tests must remain untouched. Run this on the final source
commit and matching verified V8 SDK before claiming even the restricted scope.
