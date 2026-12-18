# Canvas capture and placeholder sizing

The retained focused control records Chrome 158.0.8127.88 passing five of nine pinned WPT subtests, with both default runtimes reproducing its results and assertion messages at the recorded inputs. Both strict lanes pass those nine in that control. The four default failures stay visible. This focused historical receipt does not certify later source or the in-progress final WPT run.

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

## Native render loop for canvas video

Use the trusted document interface record's `canvasHost` before exposing the
realm to page code. Install the existing media task scheduler and set each
document's immutable canvas origin. No guest prototype needs wrapping.

Call `setCanvasCaptureObserver(listener)` once per live document. The
synchronous trusted listener receives `(kind, item)` and records changes for
the next render step. It must not throw, enter guest code or present frames
reentrantly. Keep weak references so the host cannot pin a canvas or video.

| Kind | Item | Host action |
|---|---|---|
| `track` | Captured track or live clone | Wake interested subscribers. |
| `stream` | Stream changed by addTrack or removeTrack | Rescan weak sinks for newly selected tracks. |
| `stop` | Stopped track | Forget it and recheck sink selection. |
| `video` | Video element | Recheck after stream assignment, load, playback changes, the first paused frame or loss of the selected source. |
| `retire` | null | Drop this document's registrations and cancel scheduled work. |

For every sink, use the sink document's `selectedCanvasTrack(video)` to
choose the first live track from the private stream descriptor. Recheck
selection on render steps and stream membership changes. A null result
means no selected live track. Use `isCanvasVideoActive(video)` to distinguish
playback demand from a retained paused sink. Before its first frame a paused
sink still needs one metadata frame. A paused sink with data needs no ticks
until playback resumes. A live track with no sinks or other subscribers
does not by itself require a render loop.

Resolve the source document with `sinkHost.captureOwner(track)`. Invalid,
stopped or retired tracks return null. Get its trusted document record and
use that document’s canvas host. For each selected track, pull one frame with
`sourceHost.takeCanvasFrame(track, timestampUs)`. A null result means no
frame is due. Call `sinkHost.presentCanvasFrame(video, track, frame, nowMs)`
for each interested sink, then close the frame in a finally block. Both
clocks are monotonic, with frame timestamps in microseconds and presentation
times in milliseconds. Use a single render time for the step.

A true result means the sink copied the authenticated pixels and queued
presentation callbacks. A false result means no delivery, including a
wrong or stopped track, paused sink with data, replay, unproved source,
closed frame or denied document principal. Invalid recipients or timestamps
throw TypeError. A source from a child frame needs a source-host pull and
a sink-host publication. The existing immutable-origin check runs at the
sink even if the two V8 access tokens have been made equal.

Before retiring a realm call `setCanvasCaptureObserver(null)`. This
invalidates capture registrations and suppresses queued presentation work.
Replacing a listener also retires the previous registrations. Old tracks
and clones made from them stay ended across listener changes. A host must
not install the listener after its page has created tracks and expect
historic notifications.

The host still owns its event loop and paint clock. The receiver publishes
real pixels through `snapshotImageSource(video)` for the image pipeline.
This adapter does not provide a network decoder, audio clock, worker
transport or automatic compositor. The npm runtime still uses its bounded
read-driven video path. Run the independent Chrome video control with
`node scripts/canvas-media-sink-chrome-control.cjs "$CHROME" "$PLAYWRIGHT_CORE"`.

Chrome 158 keeps the prior video pixels when enabled changes without a new
paint, even after requestFrame. A disabled paint supplies opaque black.
Enabling again keeps that black frame until the next paint. The host rejects
presentation of a previously pulled frame after an enabled transition. This
guard does not alter the pulled frame's pixels. Assigning the same enabled
value leaves pending presentation valid.

A decoder can call `canvasHost.clearImageSourcePixels(image)` when the
source changes or a decode cannot supply verified pixels. It returns true
for an HTML image owned by this document, including a repeated clear, and
false for other inputs. It does not publish new readiness or reset origin
state. Existing pattern snapshots retain their own pixels.

## Decode image pixels on demand

The native document's trusted `canvasHost.setImagePixelResolver(fn)` accepts
a synchronous callback `fn(image, currentSrc)`. Return null for no pixels or
an object with own data properties `width`, `height` and `rgba`. Use a fixed
Uint8Array or Uint8ClampedArray with four RGBA bytes per pixel, at most
4,194,304 bytes. Return the decoded resource size before density correction.
Use the host's current resource generation to choose bytes. URL equality
alone cannot prove the identity of a resource.

Publish metadata with imageHost.setState and set the origin-clean flag
before making the image available. Reading metadata or calling decode()
does not itself request pixels from this resolver. A ready, clean image
with no saved pixels can request them at createPattern or a pixel snapshot,
including one taken by createImageBitmap or VideoFrame. The source document
runs the callback after the native principal check. One successful decode
supplies later reads of that generation. A nested decode on that document,
invalid output or a thrown resolver error yields no new pixels. An unavailable
result may be retried on a later read.

Clear stale bytes and the host's encoded-resource entry when the request
changes. Republishing state, explicitly clearing pixels, changing callbacks,
taint, a different owner or document retirement prevents stale publication.
Call `setImagePixelResolver(null)` before retiring the document. Captured
patterns and bitmaps keep the pixels they already own.

The verified image and captured video paths provide a format for direct
VideoFrame and ImageBitmap conversion. The pinned Chrome 158 control checks
BGRA output for direct frames and decoded image bitmaps, RGBA output for
captured video bitmaps, and the actual bytes copied to RGBA. Arbitrary host
pixel replacements do not inherit that proof. Run
`node scripts/canvas-lazy-image-chrome-control.cjs "$CHROME" "$PLAYWRIGHT_CORE"`
to repeat this control.

## Native drawImage readback

For a verified image or presented video, use `ctx.drawImage(source, 0, 0)`
on a canvas the same size as the source. The draw takes a snapshot now,
so a later image change or video frame cannot change the drawn pixels.
A loaded, clean image can invoke the source document's lazy decoder.
A pending image or a video without a frame leaves the canvas unchanged.
Drawing a ready, tainted image blocks readback with SecurityError.

Exact composition requires the default source-over state, no transform,
a verified destination and at most 1,048,576 pixels. An opaque source
pixel replaces the destination. A transparent one leaves it intact.
For valid draws outside this subset, including scaling, offsets, partial
alpha and unavailable bytes, the draw call still returns normally. Exact
snapshots then return null and public pixel readback can raise
NotSupportedError until a reset or full bitmap replacement. The renderer
must not substitute the source tag or stale pixels.

Run `node scripts/canvas-draw-source-chrome-control.cjs "$CHROME" "$PLAYWRIGHT_CORE"`
for the PNG, captured video, conversion order, no-op and taint controls.
