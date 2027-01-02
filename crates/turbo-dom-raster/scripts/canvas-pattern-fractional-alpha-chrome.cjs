// Run with: node canvas-pattern-fractional-alpha-chrome.cjs CHROME PLAYWRIGHT_CORE > fixture.json
// Fractional globalAlpha composited over a translucent background, for each of the
// supported pattern transform shapes (integer translation, uniform integer scale 2..=16,
// right-angle rotation) and for both an opaque and a translucent pattern tile.
const crypto = require('crypto');
const fs = require('fs');
const { chromium } = require(process.argv[3]);
(async () => {
  const browser = await chromium.launch({executablePath: process.argv[2], headless: true});
  const page = await browser.newPage();
  const cases = await page.evaluate(() => {
    const opaque = [255, 32, 48, 255, 16, 200, 64, 255, 24, 72, 220, 255, 240, 160, 32, 255];
    const translucent = [255, 32, 48, 128, 16, 200, 64, 192, 24, 72, 220, 96, 240, 160, 32, 160];
    const shapes = [
      {id: 'translate', transform: [1, 0, 0, 1, 1, 0]},
      {id: 'scale-3', transform: [3, 0, 0, 3, 0, 0]},
      {id: 'rotate-quarter', transform: [0, 1, -1, 0, 0, 0]},
    ];
    const rows = [];
    for (const shape of shapes) {
      for (const alpha of [0.25, 0.75]) {
        for (const tile of [
          {kind: 'opaque', rgba: opaque},
          {kind: 'translucent', rgba: translucent},
        ]) {
          const source = document.createElement('canvas');
          source.width = source.height = 2;
          source.getContext('2d').putImageData(
            new ImageData(new Uint8ClampedArray(tile.rgba), 2, 2), 0, 0);
          const target = document.createElement('canvas');
          target.width = 6; target.height = 4;
          const ctx = target.getContext('2d'), background = 'rgba(40,60,80,0.5)';
          ctx.fillStyle = background; ctx.fillRect(0, 0, 6, 4);
          ctx.imageSmoothingEnabled = false;
          const pattern = ctx.createPattern(source, 'repeat');
          pattern.setTransform(new DOMMatrix(shape.transform));
          ctx.fillStyle = pattern;
          ctx.globalAlpha = alpha;
          ctx.fillRect(0, 0, 6, 4);
          const paint = {__canvasPattern: {
            width: 2, height: 2, rgba: tile.rgba,
            repetition: 'repeat', transform: shape.transform,
            smoothing: false, smoothingQuality: 'low',
          }};
          const ops = [
            ['fillRect', [0, 0, 6, 4], background, '#000', '10px sans-serif', 'alphabetic', 'start', 1, 'source-over'],
            ['fillRect', [0, 0, 6, 4], paint, '#000', '10px sans-serif', 'alphabetic', 'start', alpha, 'source-over'],
          ];
          rows.push({
            id: `${shape.id}-${tile.kind}-a${alpha}`,
            ops,
            rgba: Array.from(ctx.getImageData(0, 0, 6, 4).data),
          });
        }
      }
    }
    return rows;
  });
  const probeSha256 = crypto.createHash('sha256').update(fs.readFileSync(__filename)).digest('hex');
  process.stdout.write(JSON.stringify({browser: browser.version(), probeSha256, cases}));
  await browser.close();
})().catch(error => {console.error(error); process.exit(1)});
