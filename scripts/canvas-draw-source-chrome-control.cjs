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
    const png = 'iVBORw0KGgoAAAANSUhEUgAAAAMAAAACCAYAAACddGYaAAAAEUlEQVR4nGP4z8DwH4YZkDkAm34L9XKwuTwAAAAASUVORK5CYII=';
    await page.route('**/*', (r) =>
      r.request().url().endsWith('/pixel')
        ? r.fulfill({ contentType: 'image/png', body: Buffer.from(png, 'base64') })
        : r.fulfill({ contentType: 'text/html', body: '<!doctype html><body></body>' }),
    );
    await page.goto('http://localhost/test');
    const result = await page.evaluate(async () => {
      const surface = (w, h) => {
        const c = document.createElement('canvas');
        c.width = w;
        c.height = h;
        return c.getContext('2d');
      };
      const read = async (ctx) => {
        const c = ctx.canvas;
        const frame = new VideoFrame(c, { timestamp: 0 });
        const rgba = new Uint8Array(frame.allocationSize({ format: 'RGBA' }));
        await frame.copyTo(rgba, { format: 'RGBA' });
        frame.close();
        return [Array.from(ctx.getImageData(0, 0, c.width, c.height).data), Array.from(rgba)];
      };
      const image = new Image();
      image.src = '/pixel';
      await image.decode();
      const ctx = surface(3, 2);
      let guestReads = 0;
      const poison = { get() { guestReads++; throw Error('guest'); } };
      Object.defineProperty(image, 'tagName', poison);
      Object.defineProperty(image, 'nodeName', poison);
      ctx.drawImage(image, 0, 0);
      image.removeAttribute('src');
      const red = await read(ctx);
      const overlay = surface(3, 2);
      overlay.fillStyle = 'blue';
      overlay.fillRect(0, 0, 1, 1);
      const bitmap = await createImageBitmap(overlay.canvas);
      ctx.drawImage(bitmap, 0, 0);
      for (const args of [
        [0, 0, 0, 1], [0, 0, 1, 0],
        [0, 0, 0, 1, 0, 0, 1, 1], [0, 0, 1, 0, 0, 0, 1, 1],
        [0, 0, 1, 1, 0, 0, 0, 1], [0, 0, 1, 1, 0, 0, 1, 0],
        [7, 2, 1, 1, 0, 0, 1, 1],
      ]) ctx.drawImage(bitmap, ...args);
      bitmap.close();
      const mixed = await read(ctx);
      const source = surface(1, 1);
      const stream = source.canvas.captureStream(0);
      const [track] = stream.getTracks();
      const video = document.createElement('video');
      video.muted = true;
      video.srcObject = stream;
      const played = video.play();
      await new Promise(resolve => setTimeout(resolve, 80));
      const target = surface(1, 1);
      const delivery = [];
      for (const color of ['red', 'blue']) {
        const ready = new Promise(resolve => video.requestVideoFrameCallback(resolve));
        source.fillStyle = color;
        track.requestFrame();
        source.fillRect(0, 0, 1, 1);
        await Promise.all([played, ready]);
        target.drawImage(video, 0, 0);
        delivery.push(await read(target));
      }
      track.stop();
      const cross = new Image();
      cross.src = 'http://other.example/pixel';
      await cross.decode();
      ctx.drawImage(cross, 0, 0);
      let taint;
      try { ctx.getImageData(0, 0, 1, 1); } catch (e) { taint = e.name; }
      const dest = surface(1, 1);
      const invalid = (image, x = 0) => {
        try { dest.drawImage(image, x, 0); return null; } catch (e) { return e.name; }
      };
      const broken = new Image();
      broken.src = 'data:image/png;base64,AAAA';
      await broken.decode().catch(() => {});
      const closing = await createImageBitmap(overlay.canvas);
      const offscreen = new OffscreenCanvas(0, 0);
      const cases = [
        invalid({}, { valueOf() { throw RangeError(); } }),
        invalid(closing, { valueOf() { closing.close(); return 0; } }),
        invalid(surface(0, 1).canvas),
        invalid(surface(1, 0).canvas),
        invalid(offscreen),
        invalid(broken),
        invalid(new Image()),
        invalid(document.createElementNS('http://www.w3.org/2000/svg', 'image')),
        invalid(document.createElement('video')),
      ];
      for (const candidate of [broken, new Image(), cross]) {
        for (const args of [[0, 0, 0, 1], [0, 0, 0, 1, 0, 0, 1, 1]]) {
          try {
            dest.drawImage(candidate, ...args);
            dest.getImageData(0, 0, 1, 1);
            cases.push(null);
          } catch (e) { cases.push(e.name); }
        }
      }
      const loading = new Image();
      loading.src = 'http://other.example/pixel?pending';
      for (const candidate of [loading, document.createElement('video')]) {
        try {
          dest.drawImage(candidate, 0, 0);
          dest.getImageData(0, 0, 1, 1);
          cases.push(null);
        } catch (e) { cases.push(e.name); }
      }
      return { red, mixed, delivery, guestReads, taint, cases };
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
