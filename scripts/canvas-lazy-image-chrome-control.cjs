const { chromium } = require(process.argv[3]);
const { readFileSync } = require('node:fs');
const { createHash } = require('node:crypto');
const hash = (data) => createHash('sha256').update(data).digest('hex');
(async () => {
  const executablePath = process.argv[2];
  const browser = await chromium.launch({
    executablePath,
    headless: true,
    args: ['--use-mock-keychain', '--password-store=basic'],
  });
  try {
    const page = await browser.newPage();
    await page.route('http://localhost/test', (r) =>
      r.fulfill({ contentType: 'text/html', body: '<!doctype html><body></body>' }),
    );
    await page.goto('http://localhost/test');
    const result = await page.evaluate(async () => {
      const context = () => document.createElement('canvas').getContext('2d');
      const source = context();
      source.canvas.width = source.canvas.height = 1;
      const image = new Image();
      const load = async (color) => {
        source.fillStyle = color;
        source.fillRect(0, 0, 1, 1);
        image.src = source.canvas.toDataURL();
        await image.decode();
        return [image.complete, image.naturalWidth, image.naturalHeight];
      };
      const read = (input) => {
        const ctx = context();
        if (input instanceof CanvasPattern) {
          ctx.fillStyle = input;
          ctx.fillRect(0, 0, 1, 1);
        } else ctx.drawImage(input, 0, 0);
        return Array.from(ctx.getImageData(0, 0, 1, 1).data);
      };
      const initial = await load('red');
      const redPattern = context().createPattern(image, 'repeat');
      const redBitmap = await createImageBitmap(image);
      const changed = await load('blue');
      const blueBitmap = await createImageBitmap(image);
      const bluePattern = context().createPattern(image, 'repeat');
      const frameData = async (item) => {
        const f = new VideoFrame(item, {timestamp: 1});
        const rgba = new Uint8Array(f.allocationSize({format:'RGBA'}));
        await f.copyTo(rgba, { format:'RGBA' });
        const format = f.format;
        f.close();
        return [format, ...rgba.slice(0,4)];
      };
      const frames = [await frameData(image), await frameData(redBitmap)];
      const video = document.createElement('video');
      video.muted=true;
      const stream=source.canvas.captureStream(0);
      video.srcObject=stream;
      const played=video.play();
      await new Promise(resolve=>setTimeout(resolve,80));
      stream.getTracks()[0].requestFrame();
      source.fillRect(0,0,1,1);
      await played;
      const videoBitmap = await createImageBitmap(video);
      frames.push(await frameData(video),await frameData(videoBitmap));
      stream.getTracks()[0].stop();
      image.removeAttribute('src');
      return { initial, changed, frames, pixels: [redPattern, redBitmap, bluePattern, blueBitmap].map(read) };
    });
    console.log(
      JSON.stringify(
        {
          version: browser.version(),
          executableSha256: hash(readFileSync(executablePath)),
          collectorSha256: hash(readFileSync(__filename)),
          result,
        },
        null,
        2,
      ),
    );
  } finally {
    await browser.close();
  }
})().catch((err) => {
  console.error(err);
  process.exitCode = 1;
});
