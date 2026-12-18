const { chromium } = require('playwright-core');
const fs = require('node:fs');
const { createHash } = require('node:crypto');
const hash = (file) => createHash('sha256').update(fs.readFileSync(file)).digest('hex');

async function observe(browser, end) {
  const page = await browser.newPage({ hasTouch: true, viewport: { width: 480, height: 480 } });
  const cdp = await page.context().newCDPSession(page);
  await page.setContent('<style>body{margin:0;touch-action:none;height:480px}</style>');
  await page.evaluate(() => {
    window.rows = [];
    for (const type of ['touchstart', 'touchmove', 'touchend', 'touchcancel']) {
      document.body.addEventListener(
        type,
        (e) => {
          rows.push([
            e.type,
            Array.from(e.changedTouches, (t) => t.identifier),
            Array.from(e.touches, (t) => t.identifier),
          ]);
        },
        { passive: false },
      );
    }
  });
  const fire = (type, touchPoints) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints });
  const points = (y) => [1, 2].map((id) => ({ id, x: id * 100, y, force: 0.5, radiusX: 1, radiusY: 1 }));
  await fire('touchStart', points(20));
  await fire('touchMove', points(90));
  await fire(end, []);
  const rows = await page.evaluate(() => window.rows);
  await page.close();
  return rows;
}
(async () => {
  const executablePath = process.env.CHROME;
  const launch = { headless: true, args: ['--use-mock-keychain', '--password-store=basic'] };
  const browser = await chromium.launch({ executablePath, ...launch });
  try {
    const standardExpected = ['touchend', 'touchcancel'].map((type) => [
      ['touchstart', [1, 2], [1, 2]],
      ['touchmove', [1, 2], [1, 2]],
      [type, [1, 2], []],
    ]);
    const chromeObserved = [await observe(browser, 'touchEnd'), await observe(browser, 'touchCancel')];
    console.log(
      JSON.stringify(
        {
          schema: 1,
          chromeVersion: browser.version(),
          chromeExecutableSha256: hash(executablePath),
          collector: { path: 'scripts/touch-batch-chrome.cjs', sha256: hash(__filename) },
          launch,
          controls: [
            {
              id: 'touch-contact-batch',
              test: { kind: 'direct', id: 'touch-contact-batch' },
              standardExpected,
              chromeObserved,
            },
          ],
        },
        null,
        2,
      ),
    );
  } finally {
    await browser.close();
  }
})().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
