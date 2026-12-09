// Chrome control collector for miaskiewicz/turbo-dom#618 (the Chrome-158-new DOM/canvas surface:
// the streaming/imperative *HTML family on Element.prototype and ShadowRoot.prototype, and the
// HTML-in-canvas element-image/paint members on HTMLCanvasElement.prototype). Self-contained raw
// CDP: launches a branded Chrome by path, attaches over the DevTools WebSocket, runs
// `src/chrome158_surface_probe.js` in about:blank, a data: document and a plain localhost HTTP
// document, asserts the three realms agree, records Browser.getVersion provenance and the
// executable SHA-256, pins the probe's SHA-256, and writes `src/chrome158_surface_chrome158.json`.
//
// The probe captures BOTH the own descriptor (shape) and the observable BEHAVIOR of every member,
// so turbo-dom's gated Chrome-158 profile is implemented and tested against real Chrome. Re-run it
// unchanged against a future Chrome to re-measure the same surface on a new build.
//
// Usage (run from this crate's directory):
//   node scripts/chrome158-surface-chrome-control.mjs --chrome "/abs/path/to/Google Chrome"
//     [--flags "--enable-blink-features=SomeFeature"]
//
// Uses only Node built-ins (global fetch/WebSocket, Node >= 22). No Playwright dependency.
import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import http from 'node:http';
import assert from 'node:assert';

const HERE = dirname(fileURLToPath(import.meta.url));
const PROBE_PATH = arg('--probe', join(HERE, '..', 'src', 'chrome158_surface_probe.js'));
if (arg('--probe') && !arg('--out')) throw new Error('--probe requires an explicit --out');

function arg(name, fallback) {
  const i = process.argv.indexOf(name);
  return i >= 0 && i + 1 < process.argv.length ? process.argv[i + 1] : fallback;
}
// The probe is version-agnostic: it reads whatever the live Chrome exposes for the named surface
// plus the full prototype key order, so the same script re-measures a future Chrome. `--out` lets a
// new build write its own version-named control (e.g. src/chrome159_surface_chrome159.json).
const OUT_PATH = arg('--out', join(HERE, '..', 'src', 'chrome158_surface_chrome158.json'));
const CHROME = arg('--chrome', process.env.TURBO_SURF_CHROME_PATH);
const EXTRA = arg('--flags', '').split(' ').filter(Boolean);
if (!CHROME) { console.error('pass --chrome <path> or set TURBO_SURF_CHROME_PATH'); process.exit(2); }

const probe = readFileSync(PROBE_PATH, 'utf8');
const probeSha256 = createHash('sha256').update(readFileSync(PROBE_PATH)).digest('hex');
const executableSha256 = createHash('sha256').update(readFileSync(CHROME)).digest('hex');

function waitForWs(proc) {
  return new Promise((resolve, reject) => {
    let buf = '';
    const onData = (d) => {
      buf += d.toString();
      const m = buf.match(/DevTools listening on (ws:\/\/\S+)/);
      if (m) { proc.stderr.off('data', onData); resolve(m[1]); }
    };
    proc.stderr.on('data', onData);
    setTimeout(() => reject(new Error('timeout waiting for DevTools ws\n' + buf)), 20000);
  });
}

function startServer() {
  return new Promise((resolve) => {
    const server = http.createServer((req, res) => {
      res.writeHead(200, { 'content-type': 'text/html' });
      res.end('<!doctype html><html><head></head><body>probe</body></html>');
    });
    server.listen(0, '127.0.0.1', () => resolve(server));
  });
}

async function connect(wsurl) {
  const ws = new WebSocket(wsurl);
  let id = 0;
  const pending = new Map();
  await new Promise((r, j) => { ws.onopen = r; ws.onerror = () => j(new Error('ws error')); });
  ws.onmessage = (ev) => {
    const msg = JSON.parse(ev.data);
    if (msg.id && pending.has(msg.id)) { pending.get(msg.id)(msg); pending.delete(msg.id); }
  };
  const send = (method, params = {}, sessionId) => new Promise((resolve) => {
    const myId = ++id;
    pending.set(myId, resolve);
    ws.send(JSON.stringify({ id: myId, method, params, sessionId }));
  });
  return { ws, send };
}

async function evalIn({ send }, url) {
  const { result: created } = await send('Target.createTarget', { url });
  const targetId = created.targetId;
  const { result: attached } = await send('Target.attachToTarget', { targetId, flatten: true });
  const sessionId = attached.sessionId;
  await send('Runtime.enable', {}, sessionId);
  await new Promise((r) => setTimeout(r, 400));
  // The probe is an async IIFE that resolves to the JSON string (it awaits the stream*
  // write/close round-trips), so await the promise rather than stringifying it.
  const res = await send('Runtime.evaluate', {
    expression: `(${probe.trim().replace(/;?\s*$/, '')})`,
    returnByValue: true,
    awaitPromise: true,
  }, sessionId);
  await send('Target.closeTarget', { targetId });
  if (res.result && res.result.exceptionDetails) throw new Error(JSON.stringify(res.result.exceptionDetails));
  return JSON.parse(res.result.result.value);
}

async function main() {
  const userDataDir = mkdtempSync(join(tmpdir(), 'cdp-chrome-'));
  const server = await startServer();
  const port = server.address().port;
  const args = [
    '--headless=new', '--remote-debugging-port=0', '--no-first-run',
    '--no-default-browser-check', '--use-mock-keychain', '--password-store=basic',
    `--user-data-dir=${userDataDir}`, ...EXTRA,
  ];
  const proc = spawn(CHROME, args, { stdio: ['ignore', 'ignore', 'pipe'] });
  try {
    const wsurl = await waitForWs(proc);
    const conn = await connect(wsurl);
    const { result: version } = await conn.send('Browser.getVersion');
    const aboutBlank = await evalIn(conn, 'about:blank');
    const dataUrl = await evalIn(conn, 'data:text/html,<!doctype html><body>x');
    const localhost = await evalIn(conn, `http://127.0.0.1:${port}/`);
    conn.ws.close();
    // `meta.location` is the only realm-varying field (the document URL) and is pure provenance;
    // compare shape + behavior, which must be byte-identical across the three realms.
    const comparable = (value) => value.shape ? JSON.stringify({ shape: value.shape, behavior: value.behavior }) : JSON.stringify(value);
    const same = (a, b) => comparable(a) === comparable(b);
    const realmsAgree = same(aboutBlank, dataUrl) && same(aboutBlank, localhost);
    if (!process.argv.includes('--allow-realm-differences')) assert(realmsAgree, 'realms disagree');
    const product = version.product; // e.g. "Chrome/158.0.8127.108"
    const v8 = version.jsVersion;    // e.g. "15.8.62.84"
    const revision = (version.revision || '').replace(/^@/, '');
    const control = {
      about:
        'Chrome-158-new DOM/canvas surface control for miaskiewicz/turbo-dom#618: the streaming/' +
        'imperative *HTML family on Element.prototype and ShadowRoot.prototype, and the HTML-in-canvas ' +
        'element-image/paint members on HTMLCanvasElement.prototype. Captured from real branded Chrome ' +
        '158 over raw CDP (Runtime.evaluate) in about:blank, a data: document and a plain localhost HTTP ' +
        'document; all three realms returned byte-identical results, recorded once below. For every member ' +
        'the probe records the own descriptor (shape) AND its observable behavior (return shape, DOM effect, ' +
        'thrown errors; safe *HTML sanitize, *HTMLUnsafe do not). turbo-dom exposes this surface only in its ' +
        'gated Chrome-158 profile (chrome158_surface.rs); the base build is unchanged and the Chrome-156 ' +
        'key-order control still governs the default prototypes.',
      browser: product,
      v8,
      chromeRevision: revision,
      executableSha256,
      executablePath: CHROME,
      launchFlags: args.map((a) => (a.startsWith('--user-data-dir=') ? '--user-data-dir=<fresh-temp>' : a)),
      experimentalFeatureFlags: EXTRA.length ? EXTRA.join(' ') : 'none',
      realmsVerified: ['about:blank', 'data:text/html', 'http://127.0.0.1 (localhost)'],
      capturedAt: new Date().toISOString().slice(0, 10),
      errors: [],
      probeSha256,
      result: aboutBlank,
    };
    if (arg('--probe')) control.about = 'Behavior regression control, captured unchanged in three fresh Chrome realms via --probe. See probeSha256 and executableSha256 for provenance.';
    if (!realmsAgree) {
      control.about = 'Realm-sensitive control. result is localhost; realmResults preserves all three captures without treating their differences as parity.';
      control.result = localhost;
      control.realmsAgree = false;
      control.realmResults = { aboutBlank, dataUrl, localhost };
    }
    writeFileSync(OUT_PATH, JSON.stringify(control, null, 2) + '\n');
    process.stderr.write(`wrote ${OUT_PATH} (${product}, V8 ${v8})\n`);
  } finally {
    proc.kill('SIGKILL');
    server.close();
  }
}

main().catch((e) => { console.error('FATAL', e); process.exit(1); });
