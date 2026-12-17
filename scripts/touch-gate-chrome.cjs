const { chromium } = require('playwright-core');
const fs = require('node:fs'),
  crypto = require('node:crypto');
const sha = (data) => crypto.createHash('sha256').update(data).digest('hex');
const probe = fs.readFileSync('crates/turbo-dom-browser-env/src/touch_gate_probe.js', 'utf8');
(async () => {
  const browser = await chromium.launch({
    executablePath: process.env.CHROME,
    headless: true,
    args: ['--use-mock-keychain', '--password-store=basic'],
  });
  try {
    const page = await browser.newPage({ hasTouch: true, viewport: { width: 480, height: 480 } }),
      cdp = await page.context().newCDPSession(page);
    const results = {};
    const phases = [
      'before',
      'pointerdown',
      'touchstart',
      'touchend',
      'mouseover',
      'mouseenter',
      'mousemove',
      'mousedown',
      'focus',
      'mouseup',
      'click',
      'enable',
      'ancestor',
      'inside',
      'fieldset',
      'span',
      'foreign',
      'legend',
      'second',
    ];
    for (const attr of ['disabled', 'inert', 'switch', 'remove'])
      for (const phase of attr === 'switch' || attr === 'remove'
        ? ['touchend', 'mouseover', 'mouseenter', 'mousedown', 'mouseup', 'release', 'common', 'removeup']
        : phases) {
        const scenario = attr + '-' + phase;
        await page.goto(
          'data:text/html,' +
            encodeURIComponent(
              '<!doctype html><style>*{padding:0;margin:0;border:0;touch-action:none}button,#s,#a{display:block;width:100px;height:100px}</style><body>',
            ),
        );
        await page.evaluate('(' + probe + ')(' + JSON.stringify(scenario) + ')');
        await cdp.send('Input.dispatchTouchEvent', {
          type: 'touchStart',
          touchPoints: [{ id: 7, x: 50, y: 50, radiusX: 2, radiusY: 3, force: 0.5 }],
        });
        await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
        await page.waitForTimeout(70);
        results[scenario] = await page.evaluate(() => gate);
      }
    console.log(
      JSON.stringify({
        version: browser.version(),
        chromeSha256: sha(fs.readFileSync(process.env.CHROME)),
        probeSha256: sha(probe),
        results,
      }),
    );
  } finally {
    await browser.close();
  }
})();
