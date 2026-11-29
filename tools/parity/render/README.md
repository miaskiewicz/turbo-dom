# Chrome Stable paint and geometry control

This independent producer control reuses **inputs and probe coordinates** for five
text-free cases from `crates/turbo-dom-raster/tests/fixtures/paint_chrome156.json`.
It never overwrites the historical fixture and does not treat its expected pixels
or coordinates as Chrome 158 evidence. A newly captured control records actual
Stable Chrome screenshots, raw RGB at every selected point and live element boxes.
The pinned Liberation Serif test font is loaded from repository bytes, even though
the selected cases contain no text; this does not establish text or glyph parity.
The existing case corpus, font, collector, exact browser executable and each
screenshot are hashed. Chrome viewport is 1280x800 at DPR 1.

After independently verifying the official desktop Stable release and updating the
reviewed `scripts/agent/chrome-oracle-pin.json` if required, run with the exact
pinned Chrome binary, a reviewed `playwright-core`, and a **new** output directory.
The operator must isolate the browser process from non-loopback networks; aborting
page requests alone does not constrain background traffic. Do not capture during a
coordinated timing window. The recorder requires explicit paths and refuses an
existing output directory, including a symlink.

```sh
PLAYWRIGHT_CORE=/path/to/playwright-core node tools/parity/render/chrome-stable-paint.mjs \
  --chrome /path/to/exact/stable/chrome --out /new/private/evidence/directory
cargo +stable run --locked --offline -p turbo-dom-raster --example chrome_stable_paint -- /new/private/evidence/directory
```

The producer example checks the Chrome/runtime pin, collector/font/corpus hashes,
all source HTML, selected cases and probe locations, screenshot file hashes and
its decoded pixel samples before comparing the actual local raster output and
layout geometry. Pixel samples are exact RGB; geometry uses the existing <=0.01 CSS
pixel budget. It fails on missing or extra required cases. The native raster/layout
path is independent of V8; its pass does **not** establish JS/V8 rendered-page,
live iframe, downstream consumer, text, network or full screenshot parity. The PNG
hash identifies the actual screenshot; the example checks selected samples, not
every pixel. Do not widen tolerances or change expectations to make it pass.

The recorded Chrome 158 control and local producer run match for all five cases
and 67 selected pixel/geometry observations. The receipt, raw screenshots, exact
hashes and limitations are documented in
[`chrome158-paint-local.md`](../evidence/chrome158-paint-local.md). The comparison
was run on the then-current local working tree; repeat it on the final committed
source before treating it as a final integration gate.
