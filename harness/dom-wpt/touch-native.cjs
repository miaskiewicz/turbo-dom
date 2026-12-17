'use strict';
// Run the pinned authored scripts and testharness in both engines. Adapt only
// test_driver_internal.action_sequence. Chrome supplies hit tests for these
// static, unscrolled fixtures. Refuse unrecognized actions or unstable hits.
const { execFileSync, execFile } = require('node:child_process');
const fs = require('node:fs'),
  crypto = require('node:crypto');
const { chromium } = require('playwright-core');
const revision = 'e4262470e942d456c363f674c6b5eec749845aca';
const executablePath = process.env.CHROME;
const binary = process.argv[2];
const tests = [
  'touch-events/multi-touch-touchmove.html',
  'pointerevents/pointerevent_multi_touch_pointerdown_prevented.html',
  'touch-events/mouseevents-after-touchend.tentative.html',
  'pointerevents/pointerevent_setpointercapture_pointerup_touch.html',
  'pointerevents/pointerevent_releasepointercapture_pointerup_touch.html',
];
const hashes = {};
const hash = (data) => crypto.createHash('sha256').update(data).digest('hex');
function source(path) {
  const data = execFileSync('git', ['-C', process.env.WPT_ROOT, 'show', revision + ':' + path], {
    maxBuffer: 2e6,
  });
  hashes[path] = hash(data);
  return data.toString();
}
function adapter() {
  setup({ output: false, explicit_done: true });
  add_completion_callback((tests, status) => {
    window.__complete = {
      status: status.status,
      message: status.message,
      tests: tests.map((t) => [t.name, t.status, t.message]),
    };
  });
  const point = (source, index) => ({ id: index + 1, source, x: 0, y: 0, down: false });
  test_driver_internal.action_sequence = async (sources) => {
    if (sources.some((s) => s.type !== 'pointer' && s.type !== 'none')) throw Error('Unsupported source');
    const fingers = sources.filter((s) => s.type === 'pointer').map(point);
    if (!fingers.length || fingers.some((f) => f.source.parameters.pointerType !== 'touch'))
      throw Error('Expected touch sources');
    for (let i = 0; i < Math.max(...sources.map((s) => s.actions.length)); ++i) {
      const events = [];
      for (const finger of fingers) {
        const action = finger.source.actions[i];
        if (!action || action.type === 'pause') continue;
        const { origin, type } = action;
        if (origin === 'pointer' || (action.button !== undefined && action.button !== 0))
          throw Error('Unsupported origin or button');
        if (type === 'pointerMove') {
          const { x, y } = origin === 'viewport' || !origin ? { x: 0, y: 0 } : window.__center(origin);
          finger.x = x + action.x;
          finger.y = y + action.y;
          if (!finger.down) continue;
        } else if (type === 'pointerDown') finger.down = true;
        else if (type === 'pointerUp') finger.down = false;
        else throw Error('Unsupported action ' + type);
        events.push({ type, id: finger.id, x: finger.x, y: finger.y });
      }
      if (events.length) {
        if (!events.every((e) => e.type === events[0].type)) throw Error('Mixed tick');
        await window.__tick({ phase: events[0].type, points: events });
      }
      const delay = Math.max(...sources.map((s) => s.actions[i]?.duration || 0));
      if (delay && window.__delay) await window.__delay(delay);
    }
  };
}
// The WPT resources exceed a pipe buffer. Keep the parent event loop live
// while streaming the input and handling Chrome's transport.
function replay(command, args, { input, ...options }) {
  return new Promise((resolve, reject) => {
    const child = execFile(command, args, options, (error, stdout, stderr) => {
      if (error) reject(new Error(command + ' ' + error + ' ' + stderr + ' ' + stdout));
      else resolve({ stdout, stderr });
    });
    child.stdin.on('error', reject);
    child.stdin.end(input);
  });
}
async function run(browser, path) {
  const html = source(path);
  const scripts = [
    source('resources/testharness.js'),
    source('resources/testdriver.js'),
    source('resources/testdriver-actions.js'),
    '(' + adapter + ')()',
  ];
  if (html.includes('pointerevent_support.js')) scripts.push(source('pointerevents/pointerevent_support.js'));
  const authored = [...html.matchAll(/<script(?: type='text\/javascript')?>([\s\S]*?)<\/script>/g)].map(
    (m) => m[1],
  );
  if (authored.length !== 1) throw Error('Unexpected script inventory');
  const page = await browser.newPage({ hasTouch: true, viewport: { width: 800, height: 600 } });
  const cdp = await page.context().newCDPSession(page);
  const trace = [],
    held = new Map();
  await page.exposeFunction('__deliver', async (tick) => {
    trace.push(tick);
    for (const p of tick.points) {
      if (tick.phase === 'pointerUp') held.delete(p.id);
      else held.set(p.id, { id: p.id, x: p.x, y: p.y, radiusX: 1, radiusY: 1, force: 0.5 });
    }
    const type = { pointerDown: 'touchStart', pointerUp: 'touchEnd', pointerMove: 'touchMove' }[tick.phase];
    if (type === 'touchEnd' && held.size) throw Error('Partial release unsupported by CDP adapter');
    await cdp.send('Input.dispatchTouchEvent', { type, touchPoints: [...held.values()] });
  });
  await page.route('http://wpt.test/**', (route) => {
    const file = new URL(route.request().url()).pathname;
    if (file === '/' + path) return route.fulfill({ contentType: 'text/html', body: html });
    if (file.startsWith('/resources/'))
      return route.fulfill({
        contentType: 'text/javascript',
        body:
          source(file.slice(1)) + (file.endsWith('testdriver-vendor.js') ? '\n;(' + adapter + ')();' : ''),
      });
    if (
      file === '/pointerevents/pointerevent_support.js' ||
      file === '/pointerevents/pointerevent_styles.css'
    )
      return route.fulfill({
        contentType: file.endsWith('.css') ? 'text/css' : 'text/javascript',
        body: source(file.slice(1)),
      });
    return route.abort();
  });
  await page.addInitScript(() => {
    window.__centers = {};
    window.__center = (e) => {
      const r = e.getBoundingClientRect();
      return (window.__centers[e.id] = {
        x: Math.floor(r.x + r.width / 2),
        y: Math.floor(r.y + r.height / 2),
      });
    };
    window.__delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
    window.__tick = (tick) => {
      for (const p of tick.points) {
        const hit = document.elementFromPoint(p.x, p.y);
        const path = (el) => {
          if (el.id) return '#' + CSS.escape(el.id);
          if (!el.parentElement) return el.localName;
          return (
            path(el.parentElement) +
            ' > ' +
            el.localName +
            ':nth-child(' +
            (Array.from(el.parentElement.children).indexOf(el) + 1) +
            ')'
          );
        };
        p.selector = path(hit);
        if (document.querySelector(p.selector) !== hit) throw Error('Ambiguous hit');
      }
      return window.__deliver(tick);
    };
  });
  await page.goto('http://wpt.test/' + path);
  await page.evaluate(() => done());
  await page.waitForFunction(() => window.__complete);
  const [chrome, centers, rect] = await page.evaluate(() => [
    window.__complete,
    window.__centers,
    document.querySelector('#target0')?.getBoundingClientRect().toJSON(),
  ]);
  await page.close();
  scripts.unshift(`
    let now=0,timerId=0;
    const timers=new Map();
    window.setTimeout=(fn,ms=0)=>{
      timers.set(++timerId,{fn,time:now+ms});
      if(!ms)Promise.resolve().then(()=>window.__delay(0));
      return timerId;
    };
    window.clearTimeout=id=>timers.delete(id);
    window.__delay=ms=>{
      now+=ms;
      for(const [id,t] of timers)if(t.time<=now){timers.delete(id);t.fn();}
    };`);
  scripts.push(
    `
    window.__queue=[];
    const rect=${JSON.stringify(rect)};
    if(rect){
      window.innerWidth=800;window.innerHeight=600;
      document.querySelector('#target0').getBoundingClientRect=()=>rect;
    }
    window.__center=element=>(${JSON.stringify(centers)})[element.id];
    const expectedTicks=${JSON.stringify(trace)};
    add_completion_callback(()=>{if(expectedTicks.length)window.__complete.status='incomplete action sequence'});
    window.__tick=tick=>{
      const expected=expectedTicks.shift();
      for(const [i,p] of tick.points.entries())p.selector=expected.points[i].selector;
      if(JSON.stringify(tick)!==JSON.stringify(expected))throw Error('Action drift');
      return new Promise(resolve=>{window.__resolveTick=resolve;window.__queue.push(tick)});
    };`,
    ...authored,
    'dispatchEvent(new Event("load"));done()',
  );
  if (process.env.TOUCH_INPUTS)
    fs.writeFileSync(
      process.env.TOUCH_INPUTS + '/' + path.split('/').pop() + '.json',
      JSON.stringify({ html, scripts, chrome, trace }),
    );
  const engines = {};
  if (chrome.status !== 0 || !chrome.tests.length) throw Error(path + ' Chrome harness failed');
  for (const [name, status, message] of chrome.tests) {
    const split =
      path === 'touch-events/mouseevents-after-touchend.tentative.html' &&
      name === 'Multi tap should not cause mouse events';
    if (status !== (split ? 1 : 0) || (split && !message.includes('changedTouches: 1, touches: 1')))
      throw Error(path + ' unexpected Chrome result: ' + name + ' ' + message);
  }
  for (const mode of ['chrome', 'spec']) {
    const options = {
      input: JSON.stringify({ html, scripts }),
      encoding: 'utf8',
      timeout: 20000,
      env: { ...process.env, TURBO_DOM_WPT_CONFORMANCE: mode },
    };
    const result = await replay(binary, [], options);
    const native = JSON.parse(result.stdout);
    const js = await replay(process.execPath, [__dirname + '/touch-npm.mjs'], options);
    const npm = JSON.parse(js.stdout);
    const control = JSON.parse(result.stderr.split('turbo-dom-wpt-conformance:').at(-1).trim());
    if (control.mode !== (mode === 'chrome' ? 'chrome-158' : 'spec')) throw Error('Native profile mismatch');
    for (const [engine, report] of Object.entries({ native, npm })) {
      const expected = mode === 'chrome' ? chrome.tests : chrome.tests.map(([name]) => [name, 0, null]);
      if (report.status !== 0 || JSON.stringify(report.tests) !== JSON.stringify(expected)) {
        console.error(path, mode, engine, 'result drift', JSON.stringify(report));
        process.exitCode = 1;
      }
    }
    engines[mode] = { native, npm, control };
  }
  return { path, trace, chrome, engines };
}
(async () => {
  const browser = await chromium.launch({
    executablePath,
    headless: true,
    args: ['--use-mock-keychain', '--password-store=basic'],
  });
  try {
    if (
      browser.version() !== '158.0.8127.88' ||
      hash(fs.readFileSync(executablePath)) !==
        '61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'
    )
      throw Error('Chrome control mismatch');
    const reports = [];
    for (const path of tests) reports.push(await run(browser, path));
    if (reports.flatMap((r) => r.chrome.tests).length !== 12) throw Error('WPT count drift');
    console.log(
      JSON.stringify(
        {
          revision,
          hashes,
          version: browser.version(),
          chromeSha256: hash(fs.readFileSync(executablePath)),
          probeSha256: hash(fs.readFileSync(binary)),
          reports,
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
