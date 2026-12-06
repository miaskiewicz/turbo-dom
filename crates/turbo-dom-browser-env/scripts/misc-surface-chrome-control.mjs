// Chrome control collector for gap/misc: the VisualViewport interface + window.visualViewport,
// HTMLModElement (the <ins> / <del> interface) and HTMLFrameElement / HTMLFrameSetElement (the
// legacy <frame> / <frameset>). Self-contained raw CDP: launches a branded Chrome by path,
// attaches over the DevTools WebSocket, runs `src/misc_surface_probe.js` in about:blank, a
// data: document and a plain localhost HTTP document, asserts the three realms agree, records
// Browser.getVersion provenance and the executable SHA-256, pins the probe's SHA-256, and writes
// `src/misc_surface_chrome158.json`.
//
// Usage (run from this crate's directory):
//   node scripts/misc-surface-chrome-control.mjs --chrome "/abs/path/to/Google Chrome"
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
const PROBE_PATH = join(HERE, '..', 'src', 'misc_surface_probe.js');

function arg(name, fallback) {
  const i = process.argv.indexOf(name);
  return i >= 0 && i + 1 < process.argv.length ? process.argv[i + 1] : fallback;
}
const OUT_PATH = arg('--out', join(HERE, '..', 'src', 'misc_surface_chrome158.json'));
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
    const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
    assert(same(aboutBlank, dataUrl) && same(aboutBlank, localhost), 'realms disagree');
    const product = version.product; // e.g. "Chrome/158.0.8127.108"
    const v8 = version.jsVersion;
    const revision = (version.revision || '').replace(/^@/, '');
    const control = {
      about:
        'gap/misc Chrome-158 DOM surface control: the VisualViewport interface + window.visualViewport ' +
        '(an honest stub in turbo-dom — no layout engine, so width/height = the window inner size, scale = 1, ' +
        'every offset = 0, handlers never self-fire), HTMLModElement (the <ins>/<del> interface, cite/dateTime ' +
        'reflections) and HTMLFrameElement/HTMLFrameSetElement (the legacy <frame>/<frameset>; a <frame> is an ' +
        'HTMLFrameElement, NOT an HTMLIFrameElement). Captured from real branded Chrome 158 over raw CDP in ' +
        'about:blank, a data: document and a plain localhost HTTP document; all three realms returned ' +
        'byte-identical results, recorded once below. URL reflections use absolute URLs and width/height are ' +
        'captured as equality with window.innerWidth/innerHeight, so the result is realm-independent.',
      browser: product,
      v8,
      chromeRevision: revision,
      executableSha256,
      executablePath: CHROME,
      launchFlags: args.map((a) => (a.startsWith('--user-data-dir=') ? '--user-data-dir=<fresh-temp>' : a)),
      realmsVerified: ['about:blank', 'data:text/html', 'http://127.0.0.1 (localhost)'],
      capturedAt: new Date().toISOString().slice(0, 10),
      errors: [],
      probeSha256,
      result: aboutBlank,
    };
    writeFileSync(OUT_PATH, JSON.stringify(control, null, 2) + '\n');
    process.stderr.write(`wrote ${OUT_PATH} (${product}, V8 ${v8})\n`);
  } finally {
    proc.kill('SIGKILL');
    server.close();
  }
}

main().catch((e) => { console.error('FATAL', e); process.exit(1); });
