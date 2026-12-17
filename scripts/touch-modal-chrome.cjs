const { chromium } = require('playwright-core');
const fs = require('node:fs'),
  crypto = require('node:crypto');
const sha = (data) => crypto.createHash('sha256').update(data).digest('hex');
const html =
  '<!doctype html><style>*{margin:0;padding:0;border:0;touch-action:none}dialog{position:fixed;inset:0 auto auto 0}#a{width:100px;height:100px}</style><main id=m><section id=outer><dialog id=d><div id=inner><button id=a type=button>tap</button></div></dialog></section></main>';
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
    for (const phase of [
      'none',
      'ancestor',
      'self',
      'inner',
      'button',
      'nonmodal',
      'closed',
      'outside',
      'after-close',
      'after-inert',
      'after-outer',
      'disabled',
      'release',
      'removed',
    ]) {
      await page.goto('data:text/html,' + encodeURIComponent(html));
      const xy = await page.evaluate((phase) => {
        const a = document.getElementById('a'),
          d = document.getElementById('d'),
          outer = document.getElementById('outer'),
          inner = document.getElementById('inner');
        if (!['none', 'after-outer'].includes(phase)) outer.setAttribute('inert', '');
        if (phase === 'button') a.setAttribute('inert', '');
        if (phase === 'inner') inner.setAttribute('inert', '');
        if (phase === 'self') d.setAttribute('inert', '');
        if (phase === 'disabled') a.setAttribute('disabled', '');
        if (phase === 'nonmodal') d.show();
        else d.showModal();
        if (phase === 'closed') d.close();
        window.rows = [];
        for (const type of 'pointerdown touchstart pointerup touchend mouseover mousemove mousedown mouseup click'.split(
          ' ',
        ))
          document.addEventListener(
            type,
            (e) => {
              rows.push([e.type, e.target.id || e.target.localName, e.isTrusted]);
              if (type === 'touchend') {
                if (phase === 'after-close') d.close();
                if (phase === 'after-inert') d.setAttribute('inert', '');
                if (phase === 'after-outer') outer.setAttribute('inert', '');
                if (phase === 'removed') d.remove();
              }
            },
            { capture: true, passive: false },
          );
        const { x, y, width, height } = a.getBoundingClientRect();
        return phase === 'outside' ? [180, 180] : [x + width / 2 || 50, y + height / 2 || 50];
      }, phase);
      const read = () =>
        page.evaluate(([x, y]) => {
          const d = document.getElementById('d'),
            n = document.elementFromPoint(x, y);
          return [d?.matches(':modal'), n?.id || n?.localName];
        }, xy);
      const before = await read();
      await cdp.send('Input.dispatchTouchEvent', {
        type: 'touchStart',
        touchPoints: [{ id: 7, x: xy[0], y: xy[1], radiusX: 2, radiusY: 3, force: 0.5 }],
      });
      if (phase === 'release') await page.evaluate(() => document.getElementById('d').close());
      await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
      await page.waitForTimeout(70);
      results[phase] = { before, after: await read(), rows: await page.evaluate(() => rows) };
    }
    console.log(
      JSON.stringify({
        version: browser.version(),
        chromeSha256: sha(fs.readFileSync(process.env.CHROME)),
        html,
        results,
      }),
    );
  } finally {
    await browser.close();
  }
})();
