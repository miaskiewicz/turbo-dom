// Local fetch for WPT fixtures. Resolves absolute (`/a/b.js`) and relative
// (`./a/b.css`, `../a/b.js`) URLs against a `root` directory on disk, reads
// the file bytes, and returns a Response-like with Chrome-compatible
// Content-Type for the extensions WPT fixtures rely on. Honest about what
// it does NOT model: no network, no CORS, no redirects, no streams, no
// cache / Vary / conditional requests.

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, writeFileSync, mkdirSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { makeLocalFetch } from '../src/runtime/local-fetch.mjs';

function withTree(spec) {
  const root = mkdtempSync(join(tmpdir(), 'turbo-dom-fetch-'));
  for (const [rel, body] of Object.entries(spec)) {
    const abs = join(root, rel);
    mkdirSync(join(abs, '..'), { recursive: true });
    writeFileSync(abs, body);
  }
  return { root, cleanup: () => rmSync(root, { recursive: true, force: true }) };
}

test('fetch resolves /-rooted paths against the tree and returns the file bytes', async () => {
  const { root, cleanup } = withTree({
    'resources/testharness.js': 'window.testharness=1;\n',
  });
  try {
    const fetch = makeLocalFetch({ root });
    const res = await fetch('/resources/testharness.js');
    assert.equal(res.ok, true);
    assert.equal(res.status, 200);
    assert.equal(res.statusText, 'OK');
    assert.equal(res.url, '/resources/testharness.js');
    assert.equal(res.headers.get('content-type'), 'text/javascript; charset=utf-8');
    assert.equal(await res.text(), 'window.testharness=1;\n');
  } finally { cleanup(); }
});

test('fetch resolves relative paths against the request base URL', async () => {
  const { root, cleanup } = withTree({
    'dom/nodes/support/foo.css': 'body{}',
  });
  try {
    const fetch = makeLocalFetch({ root, base: '/dom/nodes/Document.html' });
    const res = await fetch('./support/foo.css');
    assert.equal(res.ok, true);
    assert.equal(res.headers.get('content-type'), 'text/css; charset=utf-8');
    assert.equal(await res.text(), 'body{}');
  } finally { cleanup(); }
});

test('fetch returns 404 (ok=false) for a missing file, not a throw', async () => {
  const { root, cleanup } = withTree({ 'present.js': 'ok' });
  try {
    const fetch = makeLocalFetch({ root });
    const res = await fetch('/missing.js');
    assert.equal(res.ok, false);
    assert.equal(res.status, 404);
    assert.equal(res.statusText, 'Not Found');
    assert.equal(await res.text(), '');
  } finally { cleanup(); }
});

test('fetch clips root-escape attempts and reports 404 for the missing file', async () => {
  // URL parsing normalizes `/../../etc/passwd` to `/etc/passwd`, so the
  // resolved path lives INSIDE normRoot (which has no `/etc/passwd`); the
  // readFileSync 404 branch answers.
  const { root, cleanup } = withTree({ 'kept.js': 'ok' });
  try {
    const fetch = makeLocalFetch({ root });
    const res = await fetch('/../../etc/passwd');
    assert.equal(res.ok, false);
    assert.equal(res.status, 404);
  } finally { cleanup(); }
});

test('fetch 404s a directory (statSync.isFile() false)', async () => {
  const { root, cleanup } = withTree({ 'nested/kept.js': 'ok' });
  try {
    const fetch = makeLocalFetch({ root });
    const res = await fetch('/nested');
    assert.equal(res.ok, false);
    assert.equal(res.status, 404);
  } finally { cleanup(); }
});

test('fetch rejects an absolute URL at an unsupported protocol', async () => {
  const { root, cleanup } = withTree({});
  try {
    const fetch = makeLocalFetch({ root });
    await assert.rejects(() => fetch('ftp://turbo.local/a.js'), /unsupported protocol/i);
  } finally { cleanup(); }
});

test('fetch rejects an absolute URL at a non-local origin', async () => {
  const { root, cleanup } = withTree({});
  try {
    const fetch = makeLocalFetch({ root });
    await assert.rejects(() => fetch('https://example.com/a.js'), /non-local origin|unsupported/i);
  } finally { cleanup(); }
});

test('fetch falls back to the raw pathname when decodeURIComponent throws', async () => {
  // An invalid percent-escape (`%ZZ`) survives URL parsing (it stays as text),
  // but decodeURIComponent throws URIError on it. The fetch must fall back to
  // the raw, undecoded pathname — not surface the error.
  const { root, cleanup } = withTree({ '%ZZ-raw.js': 'ok' });
  try {
    const fetch = makeLocalFetch({ root });
    const res = await fetch('/%ZZ-raw.js');
    assert.equal(res.ok, true);
    assert.equal(await res.text(), 'ok');
  } finally { cleanup(); }
});

test('fetch accepts a Request-like object and a URL object', async () => {
  const { root, cleanup } = withTree({ 'a.js': 'ok' });
  try {
    const fetch = makeLocalFetch({ root });
    const url = new URL('http://turbo.local/a.js');
    const byUrl = await fetch(url);
    assert.equal(await byUrl.text(), 'ok');
    const byReqLike = await fetch({ url: '/a.js' });
    assert.equal(await byReqLike.text(), 'ok');
  } finally { cleanup(); }
});

test('response bytes are available as text, arrayBuffer, json and blob', async () => {
  const { root, cleanup } = withTree({
    'a.txt': 'hello',
    'a.json': '{"n":1}',
  });
  try {
    const fetch = makeLocalFetch({ root });
    const t = await fetch('/a.txt');
    assert.equal(await t.text(), 'hello');
    const ab = await (await fetch('/a.txt')).arrayBuffer();
    assert.equal(new TextDecoder().decode(new Uint8Array(ab)), 'hello');
    const j = await (await fetch('/a.json')).json();
    assert.deepEqual(j, { n: 1 });
    const b = await (await fetch('/a.txt')).blob();
    assert.equal(typeof b.text, 'function');
    assert.equal(await b.text(), 'hello');
  } finally { cleanup(); }
});

test('headers.get is case-insensitive, headers.has mirrors it', async () => {
  const { root, cleanup } = withTree({ 'x.js': 'ok' });
  try {
    const fetch = makeLocalFetch({ root });
    const res = await fetch('/x.js');
    assert.equal(res.headers.get('Content-Type'), 'text/javascript; charset=utf-8');
    assert.equal(res.headers.get('content-type'), 'text/javascript; charset=utf-8');
    assert.equal(res.headers.has('CONTENT-TYPE'), true);
    assert.equal(res.headers.has('x-missing'), false);
    assert.equal(res.headers.get('x-missing'), null);
  } finally { cleanup(); }
});

test('content type derives from the extension (html/css/js/json/svg/png fallback application/octet-stream)', async () => {
  const { root, cleanup } = withTree({
    'a.html': '<p>', 'b.css': 'p{}', 'c.js': 'x', 'd.json': '{}',
    'e.svg': '<svg/>', 'f.png': Buffer.from([0x89, 0x50]), 'g.xml': '<x/>',
    'h.xhtml': '<x/>', 'i.bin': Buffer.from([0]),
  });
  try {
    const fetch = makeLocalFetch({ root });
    const ct = async (p) => (await fetch(p)).headers.get('content-type');
    assert.equal(await ct('/a.html'), 'text/html; charset=utf-8');
    assert.equal(await ct('/b.css'), 'text/css; charset=utf-8');
    assert.equal(await ct('/c.js'), 'text/javascript; charset=utf-8');
    assert.equal(await ct('/d.json'), 'application/json');
    assert.equal(await ct('/e.svg'), 'image/svg+xml');
    assert.equal(await ct('/f.png'), 'image/png');
    assert.equal(await ct('/g.xml'), 'application/xml');
    assert.equal(await ct('/h.xhtml'), 'application/xhtml+xml');
    assert.equal(await ct('/i.bin'), 'application/octet-stream');
  } finally { cleanup(); }
});
