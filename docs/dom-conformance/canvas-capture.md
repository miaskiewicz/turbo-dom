# Canvas capture and placeholder sizing

Chrome 158.0.8127.88 passes five of the nine pinned WPT subtests. Both default runtimes reproduce its results and assertion messages. Strict mode passes all nine in both runtimes. The four default failures stay visible.

The full upstream document identities, resource hashes and Chrome results are in [harness/dom-wpt/oracles/canvas-capture-chrome-158.json](../../harness/dom-wpt/oracles/canvas-capture-chrome-158.json).

## canvas-placeholder-size

Chrome 158 still applies the content attributes as sizing hints for a placeholder after transfer. Strict mode uses the backing store dimensions for intrinsic size and aspect ratio. See the [standard](https://html.spec.whatwg.org/multipage/canvas.html#attr-canvas-width).

WPT variant `/html/canvas/offscreen/manual/the-offscreen-canvas/offscreencanvas.placeholder.size.html` at `e4262470e942d456c363f674c6b5eec749845aca`.

- The width and height content attributes do not resize a placeholder canvas
- Transferring the OffscreenCanvas preserves the placeholder size
- The width and height content attributes do not change the aspect ratio of a placeholder canvas

## canvas-track-resize

Chrome 158 reports the last delivered capture size immediately after a resize. Strict mode follows the tentative WPT and reports the current canvas dimensions. This is a tentative interpretation. See the [standard](https://www.w3.org/TR/mediacapture-streams/#dom-mediastreamtrack-getsettings).

WPT variant `/mediacapture-fromelement/HTMLCanvasElement-captureStream-settings.tentative.html` at `e4262470e942d456c363f674c6b5eec749845aca`.

- HTMLCanvasElement.captureStream() creates tracks that populate resolution settings

## Reproduction

Run these commands from the repository root with the pinned WPT checkout and browser. The browser test intercepts all requests and serves only local fixture bytes. The harness asserts exact Chrome results and zero strict failures. It does not convert expected differences into WPT passes.

```sh
cargo build --locked -p turbo-dom-browser-env --features host-internals --example wpt_async_probe
node harness/dom-wpt/canvas-capture-control.mjs "$WPT" "$CARGO_TARGET_DIR/debug/examples/wpt_async_probe" "$CHROME" "$PLAYWRIGHT_CORE"
node scripts/canvas-capture-chrome-control.cjs "$CHROME" "$PLAYWRIGHT_CORE"
node --test test/canvas-capture.test.mjs
```

## Host contract and limits

The native canvas host exposes `takeCanvasFrame(track, timestampUs)` to the render loop. Supply a monotonic timestamp in microseconds at each paint. A due frame is an owned VideoFrame. Close it after copying. A null result means no frame. The host decoder must call `setOriginClean(source, false)` on tainted images before use. The serializer must validate the graph before calling `cloneOffscreen(source, transferList)` for a single direct, context-free transfer. A strict layout host applies `layoutSize(canvas)` to intrinsic sizing after cascade. See the opt-in WPT host in `examples/wpt_canvas_host` for direct transfer and layout. The browser host still owns scheduling, input provenance, and serializer integration.

Worker transfer, arbitrary clone graphs and unproved raster sources are outside this adapter. Native snapshots require the existing exact CPU pixel path. The npm frame adapter calls `setCanvasDocumentActivity(document, isActive)` from `src/runtime/canvas.mjs` so tracks retire with their source frame. Ordinary environment resets retire earlier tracks. Hosts without frame ownership need to register that callback for iframe teardown. The npm path supports bounded integer solid fills and same-size canvas or video copies. It rejects external image sources and has no worker compositor. It samples video on ready-state and draw reads and supports intrinsic dimensions with an optional pixel width. It does not claim general CSS layout, Chrome function source identity, or a full media player. Both paths use eager CPU bitmap updates. The independent Chrome control checks visible results after a paint and records the browser’s deferred resize. It does not prove identical presentation timing.
