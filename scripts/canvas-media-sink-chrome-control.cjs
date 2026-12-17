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
    const result = await page.evaluate(async () => {
      const make = (tag) => document.createElement(tag),
        sleep = (ms) => new Promise((r) => setTimeout(r, ms));
      const canvas = make('canvas'),
        v = make('video'),
        ctx = canvas.getContext('2d');
      canvas.width = 8;
      canvas.height = 4;
      v.muted = true;
      const stream = canvas.captureStream(0),
        [track] = stream.getTracks();
      document.body.append(v);
      const events = [],
        seen = [];
      for (const type of [
        'loadstart',
        'loadedmetadata',
        'loadeddata',
        'canplay',
        'canplaythrough',
        'resize',
        'playing',
        'waiting',
        'play',
        'pause',
        'ended',
        'emptied',
      ])
        v.addEventListener(type, () => events.push(type));
      const sample = () => {
        const read = make('canvas').getContext('2d');
        read.drawImage(v, 0, 0);
        return Array.from(read.getImageData(0, 0, 1, 1).data);
      };
      const state = () => [
        v.readyState,
        v.networkState,
        v.videoWidth,
        v.videoHeight,
        v.paused,
        v.ended,
        v.duration === Infinity,
      ];
      const draw = async (color) => {
        const id = v.requestVideoFrameCallback(() => events.push('cancelled'));
        v.cancelVideoFrameCallback(id);
        const shown = new Promise((resolve) =>
          v.requestVideoFrameCallback(function (now, m) {
            'use strict';
            seen.push([
              m.width,
              m.height,
              m.presentedFrames,
              this === undefined,
              this === null,
              this === v,
              this === window,
              Number.isFinite(now),
              Number.isFinite(m.mediaTime),
              Number.isFinite(m.expectedDisplayTime),
            ]);
            resolve();
          }),
        );
        track.requestFrame();
        ctx.fillStyle = color;
        ctx.fillRect(0, 0, 8, 4);
        await Promise.race([
          shown,
          sleep(2000).then(() => {
            throw Error('missing frame');
          }),
        ]);
        return sample();
      };
      v.srcObject = stream;
      let played = false;
      const playing = v.play().then(() => {
        played = true;
      });
      await sleep(100);
      const before = state(),
        beforePlaying = played;
      const red = await draw('red');
      await playing;
      await sleep(75);
      const first = state();
      const withoutPaint = async (enabled) => {
        track.enabled = enabled;
        track.requestFrame();
        await sleep(220);
        return sample();
      };
      const disabledWithoutPaint = await withoutPaint(false);
      const black = await draw('red');
      const enabledWithoutPaint = await withoutPaint(true);
      const blue = await draw('blue');
      const shown = state();
      track.stop();
      await sleep(100);
      const ended = state();
      const afterEvents = events.slice();
      v.srcObject = null;
      await sleep(80);
      return {
        before,
        beforePlaying,
        first,
        red,
        disabledWithoutPaint,
        black,
        enabledWithoutPaint,
        blue,
        seen,
        shown,
        ended,
        events: afterEvents,
        reset: state(),
      };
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
