// Local fetch for WPT fixtures (test-time only).
//
// `makeLocalFetch({ root, base? })` builds a fetch(input, init) that:
//   - accepts a string, a URL instance, or a {url} Request-like
//   - resolves `/…` paths against `root` on disk
//   - resolves relative paths against `base` (the request URL of the HTML
//     document being driven through the WPT runner) — which itself is
//     interpreted as a path under `root`
//   - rejects URLs at any non-local origin with a TypeError
//   - returns a minimal Response: .ok, .status, .statusText, .url, .headers
//     (case-insensitive .get / .has), .text(), .arrayBuffer(), .blob(), .json()
//   - returns a 404 Response (ok=false) for a missing file — never throws
//     for "not found", matching the spec contract for a non-network error
//     returned as a response
//
// Honest about what it does NOT model: no network, no CORS, no redirects,
// no streams (body is already an in-memory buffer), no cache, no abort
// via AbortSignal, no HEAD/PUT/DELETE (every request reads bytes).

import { readFileSync, statSync } from 'node:fs';
import { resolve as resolvePath } from 'node:path';

const CT_BY_EXT = {
  html: 'text/html; charset=utf-8',
  htm: 'text/html; charset=utf-8',
  css: 'text/css; charset=utf-8',
  js: 'text/javascript; charset=utf-8',
  mjs: 'text/javascript; charset=utf-8',
  json: 'application/json',
  svg: 'image/svg+xml',
  png: 'image/png',
  jpg: 'image/jpeg',
  jpeg: 'image/jpeg',
  gif: 'image/gif',
  webp: 'image/webp',
  avif: 'image/avif',
  xml: 'application/xml',
  xhtml: 'application/xhtml+xml',
  txt: 'text/plain; charset=utf-8',
};

function contentTypeFor(pathname) {
  const i = pathname.lastIndexOf('.');
  const ext = i >= 0 ? pathname.slice(i + 1).toLowerCase() : '';
  return CT_BY_EXT[ext] || 'application/octet-stream';
}

function makeHeaders(map) {
  const lower = {};
  for (const [k, v] of Object.entries(map)) lower[k.toLowerCase()] = v;
  return {
    get(key) { return lower[String(key).toLowerCase()] ?? null; },
    has(key) { return Object.prototype.hasOwnProperty.call(lower, String(key).toLowerCase()); },
  };
}

function makeResponse({ ok, status, statusText, url, bytes, headers }) {
  return {
    ok,
    status,
    statusText,
    url,
    headers: makeHeaders(headers || {}),
    async text() { return bytes.toString('utf8'); },
    async arrayBuffer() {
      const copy = new Uint8Array(bytes.length);
      copy.set(bytes);
      return copy.buffer;
    },
    async json() { return JSON.parse(bytes.toString('utf8')); },
    async blob() {
      const data = bytes;
      return { type: this.headers.get('content-type') || '', size: data.length, async text() { return data.toString('utf8'); } };
    },
  };
}

// Pull the request URL out of the first fetch() argument. A URL instance
// (`.href`) or a Request-like (`.url`) is accepted; everything else coerces
// via String(). The second check covers `URL` instances since URL has `.href`
// but no `.url`; the first covers `{url: '/a'}` request-likes.
function requestUrlOf(input) {
  if (input !== null && typeof input === 'object') {
    if (typeof input.url === 'string') return input.url;
    if (typeof input.href === 'string') return input.href;
  }
  return String(input);
}

// Decide what the request's pathname should be, given the user's input and the
// request base URL. The input may be absolute (http(s)://host/path), path-rooted
// (/a/b), relative (./a/b), or a bare path segment. Only local origins and the
// synthetic http://turbo.local origin are accepted; anything else rejects.
const LOCAL_HOSTS = new Set(['', 'localhost', '127.0.0.1', 'turbo.local']);
const SUPPORTED_PROTOCOLS = new Set(['http:', 'https:', 'file:']);
const SYNTHETIC_BASE = 'http://turbo.local/';

function pathnameFor(raw, base) {
  const baseUrl = new URL(base || '/', SYNTHETIC_BASE);
  const resolved = /^(?:[a-z]+:)?\/\//i.test(raw) ? new URL(raw) : new URL(raw, baseUrl);
  if (!SUPPORTED_PROTOCOLS.has(resolved.protocol)) throw new TypeError(`fetch: unsupported protocol ${resolved.protocol}`);
  if (!LOCAL_HOSTS.has(resolved.hostname)) throw new TypeError(`fetch: non-local origin ${resolved.origin}`);
  return resolved.pathname;
}

export function makeLocalFetch({ root, base } = {}) {
  const normRoot = resolvePath(root);
  return async function fetch(input) {
    const raw = requestUrlOf(input);
    const pathname = pathnameFor(raw, base);
    // URL parsing normalizes `.` and `..` segments inside the pathname, so an
    // input like `/../../etc/passwd` is already clipped at the host root by the
    // time we see it. `decodeURIComponent` turns any `%2e%2e` back into `..`
    // after that normalization — which `resolvePath(normRoot, …)` then clamps
    // because the trailing path can never escape the normalized root. A
    // non-existent file (whether due to escape attempts or an ordinary miss)
    // takes the readFileSync 404 branch.
    let decoded;
    try { decoded = decodeURIComponent(pathname); } catch { decoded = pathname; }
    const abs = resolvePath(normRoot, decoded.replace(/^\/+/, ''));
    let bytes;
    try {
      const st = statSync(abs);
      if (!st.isFile()) throw new Error('not a file');
      bytes = readFileSync(abs);
    } catch {
      return makeResponse({ ok: false, status: 404, statusText: 'Not Found', url: pathname, bytes: Buffer.alloc(0), headers: {} });
    }
    return makeResponse({
      ok: true,
      status: 200,
      statusText: 'OK',
      url: pathname,
      bytes,
      headers: { 'Content-Type': contentTypeFor(pathname), 'Content-Length': String(bytes.length) },
    });
  };
}
