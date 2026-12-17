const { chromium } = require(process.argv[3]);
const fs = require('node:fs'),
  crypto = require('node:crypto'),
  sha = (x) => crypto.createHash('sha256').update(x).digest('hex');
const browserPath = process.argv[2];
(async () => {
  const b = await chromium.launch({
    executablePath: browserPath,
    headless: true,
    args: ['--use-mock-keychain', '--password-store=basic'],
  });
  try {
    const p = await b.newPage();
    await p.route('**/*', (r) =>
      r.request().url().startsWith('http://other.example/')
        ? r.fulfill({
            contentType: 'image/png',
            body: Buffer.from(
              'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVQIW2P4//8/AwAI/AL+KDvXFAAAAABJRU5ErkJggg==',
              'base64',
            ),
          })
        : r.fulfill({
            contentType: 'text/html',
            body: '<!doctype html><body></body>',
          }),
    );
    await p.goto('http://localhost/test');
    const probe = fs.readFileSync(
      'crates/turbo-dom-browser-env/src/canvas_capture_probe.js',
      'utf8',
    );
    const result = await p.evaluate(probe);
    const facts = await p.evaluate(async () => {
      const canvas = document.createElement('canvas'),
        out = {};
      canvas.width = canvas.height = 8;
      document.body.append(canvas);
      const o = canvas.transferControlToOffscreen();
      const err = (f) => {
        try {
          f();
          return null;
        } catch (e) {
          return [e.name, e.message];
        }
      };
      out.noTransfer = err(() => structuredClone(o));
      const m = structuredClone(o, { transfer: [o] });
      out.detach = [
        o.width,
        o.height,
        m.width,
        m.height,
        err(() => o.getContext('2d')),
        err(() => {
          o.width = 20;
        }),
        err(() => structuredClone(o, { transfer: [o] })),
      ];
      const ctx = m.getContext('2d');
      out.busy = err(() => structuredClone(m, { transfer: [m] }));
      out.settings = canvas.captureStream().getTracks()[0].getSettings();
      delete out.settings.deviceId;
      const track = canvas.captureStream(0).getTracks()[0],
        reader = new MediaStreamTrackProcessor({ track }).readable.getReader();
      const sleep = (t) => new Promise((r) => setTimeout(r, t));
      const frame = async () => {
        const read = await Promise.race([reader.read(), sleep(1000)]);
        if (!read) return 'timeout';
        const f = read.value;
        if (!f) return 'closed';
        const pixels = new Uint8Array(f.allocationSize({ format: 'RGBA' }));
        await f.copyTo(pixels, { format: 'RGBA' });
        f.close();
        return Array.from(pixels.slice(0, 4));
      };
      const px = () => {
        const c = document.createElement('canvas').getContext('2d');
        c.drawImage(canvas, 0, 0);
        return Array.from(c.getImageData(0, 0, 1, 1).data);
      };
      ctx.clearRect(0, 0, 8, 8);
      out.initial = await frame();
      await sleep(100);
      track.requestFrame();
      ctx.fillStyle = '#ff0000';
      ctx.fillRect(0, 0, 8, 8);
      await sleep(120);
      out.red = [px(), await frame()];
      track.requestFrame();
      ctx.fillStyle = '#0000ff';
      ctx.fillRect(0, 0, 8, 8);
      await sleep(120);
      out.blue = [px(), await frame()];
      track.enabled = false;
      track.requestFrame();
      ctx.fillStyle = '#ff0000';
      ctx.fillRect(0, 0, 8, 8);
      await sleep(120);
      out.disabled = [px(), await frame()];
      track.enabled = true;
      m.width = 4;
      ctx.fillRect(0, 0, 4, 8);
      out.resize = [canvas.width, canvas.getAttribute('width')];
      await sleep(100);
      out.resize.push(canvas.width, canvas.getAttribute('width'));
      track.stop();
      await reader.cancel();
      const img = new Image();
      img.src = 'http://other.example/img.png';
      await img.decode();
      const c = document.createElement('canvas');
      c.getContext('2d').drawImage(img, 0, 0);
      out.taint = err(() => c.captureStream());
      const read = document.createElement('canvas').getContext('2d');
      out.optionsTaint = err(() =>
        read.getImageData(0, 0, 1, 1, {
          get colorSpace() {
            read.drawImage(img, 0, 0);
            return 'srgb';
          },
        }),
      );
      out.taintedReads = [
        err(() => c.getContext('2d').getImageData(0, 0, 1, 1)),
        err(() => c.toDataURL()),
        err(() => c.toBlob(() => {})),
      ];
      const invalid = document.createElement('canvas'),
        cc = invalid.getContext('2d');
      out.invalidDraw = [
        err(() => cc.drawImage(img)),
        err(() => cc.drawImage(img, NaN, 0)),
        err(() => invalid.captureStream()),
      ];
      const adoptedFrame = document.createElement('iframe');
      document.body.appendChild(adoptedFrame);
      const childCanvas = adoptedFrame.contentDocument.createElement('canvas'),
        track2 = childCanvas.captureStream().getTracks()[0];
      document.adoptNode(childCanvas);
      adoptedFrame.remove();
      out.adopted = [track2.readyState, track2.canvas === childCanvas];
      track2.stop();
      const surface = () => {
        const el = document.createElement('canvas');
        el.width = el.height = 1;
        return el.getContext('2d');
      };
      const a = surface(),
        src = surface();
      const colors = () => Array.from(a.getImageData(0, 0, 1, 1).data);
      a.fillStyle = 'red';
      a.fillRect(0, 0, 1, 1);
      a.drawImage(src.canvas, 0, 0);
      out.transparentOverRed = colors();
      a.fillStyle = 'blue';
      a.fillRect(1, 1, -1, -1);
      out.negativeExtent = colors();
      a.clearRect(0, 0, 1, 1);
      a.fillRect(0, 0, 0.5, 1);
      out.fractional = colors();
      return out;
    });
    console.log(
      JSON.stringify(
        {
          version: b.version(),
          executableSha256: sha(fs.readFileSync(browserPath)),
          probeSha256: sha(probe),
          result,
          facts,
        },
        null,
        2,
      ),
    );
  } finally {
    await b.close();
  }
})();
