const { chromium } = require('playwright-core');
const fs = require('node:fs'),
  crypto = require('node:crypto');
const executablePath = process.env.CHROME;
const sha = (data) => crypto.createHash('sha256').update(data).digest('hex');
const probe = fs.readFileSync('crates/turbo-dom-browser-env/src/touch_device_probe.js', 'utf8');
(async () => {
  const browser = await chromium.launch({
    executablePath,
    headless: true,
    args: ['--use-mock-keychain', '--password-store=basic'],
  });
  try {
    const results = {};
    for (const scenario of [
      'tap',
      'touchstart',
      'touchend',
      'pointerdown',
      'move',
      'cancel',
      'multi',
      'release',
      'redirect',
      'detach',
      'frame',
      'retire',
      'navigation',
      'repeat',
      'switch',
      'focus-input',
      'mousedown',
      'shadow-open',
      'shadow-closed',
      'poison',
    ]) {
      const page = await browser.newPage({ hasTouch: true, viewport: { width: 480, height: 480 } });
      const cdp = await page.context().newCDPSession(page);
      const html =
        '<style>body{margin:0;touch-action:none}div{width:100px;height:100px;float:left;touch-action:none}</style><div id=a></div><div id=b></div>';
      const inputs = scenario === 'focus-input' || scenario === 'mousedown';
      const child = ['frame', 'retire', 'navigation'].includes(scenario);
      await page.goto(
        'data:text/html,' +
          encodeURIComponent(
            child
              ? '<iframe style="position:absolute;left:40px;top:50px;border:none"></iframe>'
              : inputs
                ? '<style>body{margin:0}input{box-sizing:border-box;width:40px;height:40px;padding:0}</style><input id=a><input id=b>'
                : html,
          ),
      );
      if (child)
        await cdp.send('Runtime.evaluate', {
          expression: 'frames[0].document.write(' + JSON.stringify(html) + ');frames[0].document.close()',
        });
      const run = (expression) =>
        cdp.send('Runtime.evaluate', { expression, userGesture: false, returnByValue: true }).then((r) => {
          if (r.exceptionDetails) throw Error(r.exceptionDetails.exception.description);
          return r.result.value;
        });
      if (scenario === 'tap')
        results.captureIdl = await run(`(()=>{
        const a=document.getElementById('a'),rows=[];
        for(const name of ['setPointerCapture','releasePointerCapture','hasPointerCapture']) {
           let reads=0;
           const bad={valueOf(){reads++;throw 42}};
           for(const [target,params] of [[{},[bad]],[a,[]],[a,[bad]]]) {
             try {a[name].apply(target,params)}catch(e){rows.push([name,e.name||e,reads])}
           }
        }
        return rows;
      })()`);
      if (inputs) await run('document.getElementById("b").focus()');
      await run(
        child
          ? 'const old=frames[0]; old.eval(' +
              JSON.stringify('(' + probe + ')') +
              ')("tap"); const rows=old.touchLog'
          : '(' + probe + ')(' + JSON.stringify(scenario) + ');const rows=touchLog',
      );
      const p = (id, x) => ({
        id,
        x: x + (child ? 40 : 0),
        y: 20 + (child ? 50 : 0),
        radiusX: 2,
        radiusY: 3,
        force: 0.5,
      });
      const fire = (type, ...touchPoints) =>
        cdp.send('Input.dispatchTouchEvent', { type: 'touch' + type, touchPoints });
      await fire('Start', p(7, 20));
      if (scenario === 'multi') await fire('Start', p(7, 20), p(9, 150));
      if (['move', 'release', 'redirect', 'cancel', 'shadow-open', 'shadow-closed'].includes(scenario))
        await fire('Move', p(7, 130));
      if (scenario === 'retire') await run('document.querySelector("iframe").remove()');
      if (scenario === 'navigation') {
        await run('document.querySelector("iframe").srcdoc="<body>replacement"');
        await page.waitForTimeout(100);
      }
      await fire(scenario === 'cancel' ? 'Cancel' : 'End');
      if (scenario === 'repeat' || scenario === 'switch') {
        await fire('Start', p(7, scenario === 'repeat' ? 20 : 150));
        await fire('End');
      }
      await page.waitForTimeout(100);
      results[scenario] = await run('rows');
      await page.close();
    }
    console.log(
      JSON.stringify(
        {
          version: browser.version(),
          chromeSha256: sha(fs.readFileSync(executablePath)),
          probeSha256: sha(probe),
          results,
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
