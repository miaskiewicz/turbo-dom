// Chrome 158 OffscreenCanvas public pixel readback (turbo-dom#673):
// getImageData (full/partial/negative/out-of-bounds/alpha-roundtrip),
// transferToImageBitmap round-trip through drawImage, blank canvas after
// transfer, and convertToBlob('image/png') type + decoded pixels. The decode
// step collapses Chrome's compressed PNG stream vs the in-tree stored-block
// stream. Only image/png is in scope; other MIME types (jpeg/webp) stay
// outside this slice.
(async () => {
  const out = [];
  const read = (ctx, x, y, w, h) =>
    Array.from(ctx.getImageData(x, y, w, h).data);
  const src = new OffscreenCanvas(3, 2);
  const ctx = src.getContext('2d');
  ctx.fillStyle = '#ff0000';
  ctx.fillRect(0, 0, 2, 1);
  out.push(['filled', read(ctx, 0, 0, 3, 2)]);
  out.push(['negativeDimensions', read(ctx, 2, 1, -2, -1)]);
  out.push(['outOfBounds', read(ctx, 10, 10, 2, 2)]);
  out.push(['partialOverlap', read(ctx, -1, -1, 3, 3)]);

  const alphaCanvas = new OffscreenCanvas(1, 1);
  const alphaCtx = alphaCanvas.getContext('2d');
  // A 50% alpha pixel exercises Chrome's premultiply/unpremultiply round-trip:
  // a straight-alpha putImageData survives a straight-alpha getImageData with
  // at most one step of quantisation per channel.
  alphaCtx.putImageData(
    new ImageData(new Uint8ClampedArray([128, 64, 32, 128]), 1, 1),
    0,
    0,
  );
  out.push(['alphaRoundTrip', read(alphaCtx, 0, 0, 1, 1)]);

  const bitmap = src.transferToImageBitmap();
  out.push(['canvasAfterTransfer', read(ctx, 0, 0, 3, 2)]);
  const dst = new OffscreenCanvas(3, 2);
  const dstCtx = dst.getContext('2d');
  dstCtx.drawImage(bitmap, 0, 0);
  out.push(['bitmapDrawnBack', read(dstCtx, 0, 0, 3, 2)]);
  bitmap.close();

  const blobCanvas = new OffscreenCanvas(2, 1);
  const blobCtx = blobCanvas.getContext('2d');
  blobCtx.fillStyle = '#00ff00';
  blobCtx.fillRect(0, 0, 2, 1);
  try {
    const png = await blobCanvas.convertToBlob({ type: 'image/png' });
    out.push([
      'convertToBlobPng',
      png.type,
      Array.from(new Uint8Array(await png.arrayBuffer())),
    ]);
  } catch (e) {
    out.push(['convertToBlobPng', e.name, e.message]);
  }

  // Default type: Chrome 158 encodes PNG.
  try {
    const defaultBlob = await blobCanvas.convertToBlob();
    out.push(['convertToBlobDefault', defaultBlob.type]);
  } catch (e) {
    out.push(['convertToBlobDefault', e.name]);
  }

  // Zero-area: IndexSizeError at call-time per the spec.
  const zero = new OffscreenCanvas(0, 0);
  try {
    await zero.convertToBlob({ type: 'image/png' });
    out.push(['convertToBlobZero', 'resolved']);
  } catch (e) {
    out.push(['convertToBlobZero', e.name]);
  }

  return JSON.stringify(out);
})()
