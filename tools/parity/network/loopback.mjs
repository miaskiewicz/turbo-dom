#!/usr/bin/env node
// One-connection loopback capture. Importing this module never opens a listener.
import { createHash, X509Certificate } from 'node:crypto';
import { closeSync, openSync, readFileSync, writeFileSync } from 'node:fs';
import http2 from 'node:http2';
import net from 'node:net';
import tls from 'node:tls';
import { pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';

const LIMIT = 1024 * 1024;
const PREFACE = Buffer.from('PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n');
const ALLOWED_HEADERS = new Set([':method', ':scheme', ':authority', ':path', 'user-agent', 'accept', 'accept-language', 'accept-encoding', 'sec-ch-ua', 'sec-ch-ua-mobile', 'sec-ch-ua-platform', 'sec-fetch-site', 'sec-fetch-mode', 'sec-fetch-user', 'sec-fetch-dest', 'upgrade-insecure-requests', 'priority']);

export function clientHello(bytes) {
  // Reassemble the first handshake message across TLS records. Do not interpret
  // incomplete/truncated records as a valid fingerprint.
  let pos = 0, parts = [], size = 0;
  while (pos + 5 <= bytes.length) {
    const type = bytes[pos], length = bytes.readUInt16BE(pos + 3);
    if (length > 18432) throw Error('TLS record too large');
    if (pos + 5 + length > bytes.length) return null;
    if (type !== 22) throw Error('expected TLS handshake record');
    const part = bytes.subarray(pos + 5, pos + 5 + length);
    parts.push(part); size += part.length; pos += 5 + length;
    if (size > LIMIT) throw Error('ClientHello too large');
    const data = Buffer.concat(parts, size);
    if (data.length >= 4) {
      if (data[0] !== 1) throw Error('expected ClientHello');
      const need = 4 + data.readUIntBE(1, 3);
      if (need > LIMIT) throw Error('ClientHello too large');
      if (data.length >= need) return data.subarray(0, need);
    }
  }
  return null;
}

export class H2Frames {
  constructor() { this.buffer = Buffer.alloc(0); this.preface = false; this.frames = []; this.total = 0; }
  feed(data) {
    this.total += data.length;
    if (this.total > LIMIT) throw Error('HTTP/2 capture exceeds limit');
    this.buffer = Buffer.concat([this.buffer, data]);
    if (!this.preface) {
      if (this.buffer.length < PREFACE.length) return;
      if (!this.buffer.subarray(0, PREFACE.length).equals(PREFACE)) throw Error('invalid HTTP/2 preface');
      this.buffer = this.buffer.subarray(PREFACE.length); this.preface = true;
    }
    while (this.buffer.length >= 9) {
      const length = this.buffer.readUIntBE(0, 3);
      if (length > LIMIT) throw Error('HTTP/2 frame too large');
      if (this.buffer.length < 9 + length) return;
      const type = this.buffer[3], flags = this.buffer[4], stream = this.buffer.readUInt32BE(5) & 0x7fffffff;
      const payload = this.buffer.subarray(9, 9 + length);
      const frame = { type, flags, stream, length };
      if (type === 4) {
        if (stream !== 0 || length % 6 || ((flags & 1) && length)) throw Error('invalid SETTINGS frame');
        frame.settings = [];
        for (let i = 0; i < length; i += 6) frame.settings.push([payload.readUInt16BE(i), payload.readUInt32BE(i + 2)]);
      }
      if (type === 8) {
        if (length !== 4) throw Error('invalid WINDOW_UPDATE frame');
        frame.increment = payload.readUInt32BE(0) & 0x7fffffff;
      }
      this.frames.push(frame);
      if (this.frames.length > 4096) throw Error('too many HTTP/2 frames');
      this.buffer = this.buffer.subarray(9 + length);
    }
  }
  complete() { return this.preface && this.buffer.length === 0; }
}

export function sanitizeHeaders(rawHeaders) {
  if (!Array.isArray(rawHeaders) || rawHeaders.length % 2) throw Error('invalid decoded header list');
  const result = [];
  for (let i = 0; i < rawHeaders.length; i += 2) {
    const name = String(rawHeaders[i]).toLowerCase();
    const value = String(rawHeaders[i + 1]);
    const safeNoCache = (name === 'pragma' || name === 'cache-control') && value === 'no-cache';
    result.push([name, (safeNoCache || ALLOWED_HEADERS.has(name)) && (name !== ':path' || value === '/parity') ? value : '<redacted>']);
  }
  return result;
}

const hash = (bytes) => createHash('sha256').update(bytes).digest('hex');
function listen(server) { return new Promise((resolve, reject) => { server.once('error', reject); server.listen(0, '127.0.0.1', () => resolve(server.address().port)); }); }
function stop(server) { try { server.close(); } catch {} }

async function main() {
  const { values } = parseArgs({ options: { cert: { type: 'string' }, key: { type: 'string' }, out: { type: 'string' }, timeout: { type: 'string', default: '15000' } } });
  if (!values.cert || !values.key || !values.out) throw Error('require --cert --key --out');
  const timeout = Number(values.timeout);
  if (!Number.isInteger(timeout) || timeout < 1000 || timeout > 60000) throw Error('timeout must be 1000..60000 ms');
  // Reserve output before opening a socket, including symlink/existing-file rejection.
  const cert = readFileSync(values.cert), key = readFileSync(values.key);
  const certificate = new X509Certificate(cert);
  const sourceHash = hash(readFileSync(new URL(import.meta.url)));
  const output = openSync(values.out, 'wx', 0o600);
  const frames = new H2Frames(); let helloBytes = Buffer.alloc(0), hello, headers, requestCount = 0, finished = false;
  let front, secure, h2, timer; const sockets = new Set();
  const close = () => { clearTimeout(timer); for (const s of sockets) s.destroy(); [front, secure, h2].forEach(stop); closeSync(output); };
  const fail = (reason) => { if (finished) return; finished = true; writeFileSync(output, JSON.stringify({ ok: false, error: String(reason) }) + '\n'); close(); process.exitCode = 1; };
  const finish = () => {
    if (finished) return;
    if (!hello || !headers || !frames.complete() || !frames.frames.some(f => f.type === 4 && !(f.flags & 1))) return fail('incomplete hello, headers or h2 settings');
    if (hash(readFileSync(new URL(import.meta.url))) !== sourceHash) return fail('collector source changed');
    finished = true;
    const receipt = { schema: 1, ok: true, transport: 'loopback-tls-h2', timestamp_utc: new Date().toISOString(), collector_sha256: sourceHash, node_version: process.version, openssl_version: process.versions.openssl, certificate_der_sha256: hash(certificate.raw), certificate_spki_sha256: hash(certificate.publicKey.export({ type: 'spki', format: 'der' })), client_hello_hex: hello.toString('hex'), h2_frames: frames.frames, decoded_headers: headers, note: 'Decoded headers are redacted; compressed HEADERS payloads are not recorded.' };
    writeFileSync(output, JSON.stringify(receipt, null, 2) + '\n');
    // Give TLS/proxy buffers time to reach the client before destroying sockets.
    clearTimeout(timer); [front, secure, h2].forEach(stop); timer = setTimeout(close, 1000);
  };
  try {
    h2 = http2.createServer();
    h2.on('sessionError', fail); h2.on('error', fail);
    h2.on('stream', (stream, request, _flags, rawHeaders) => {
      if (++requestCount !== 1) return fail('multiple requests');
      if (request[':method'] !== 'GET' || request[':path'] !== '/parity') return fail('unexpected request scenario');
      try { headers = sanitizeHeaders(rawHeaders); } catch (error) { return fail(error); }
      stream.on('error', fail); stream.on('data', () => {});
      stream.on('end', () => { stream.respond({ ':status': 200, 'content-type': 'text/plain' }); stream.end('ok', finish); });
    });
    const h2port = await listen(h2);
    secure = tls.createServer({ cert, key, ALPNProtocols: ['h2'] }, (socket) => {
      sockets.add(socket);
      if (socket.alpnProtocol !== 'h2') return fail('ALPN did not negotiate h2');
      const backend = net.connect(h2port, '127.0.0.1'); sockets.add(backend);
      backend.on('error', fail); socket.on('error', fail);
      socket.on('data', (data) => { try { frames.feed(data); } catch (error) { fail(error); } });
      socket.pipe(backend).pipe(socket);
    });
    secure.on('tlsClientError', fail); secure.on('error', fail);
    const securePort = await listen(secure);
    front = net.createServer((socket) => {
      if (sockets.size) return fail('multiple connections');
      sockets.add(socket);
      const backend = net.connect(securePort, '127.0.0.1'); sockets.add(backend);
      backend.on('error', fail); socket.on('error', fail);
      socket.on('data', (data) => {
        if (hello) return;
        try { helloBytes = Buffer.concat([helloBytes, data]); if (helloBytes.length > LIMIT) throw Error('ClientHello capture exceeds limit'); hello = clientHello(helloBytes); } catch (error) { fail(error); }
      });
      socket.pipe(backend).pipe(socket);
    });
    front.on('error', fail);
    const port = await listen(front);
    timer = setTimeout(() => fail('capture timed out'), timeout);
    console.log(JSON.stringify({ host: '127.0.0.1', port, alpn: 'h2', timeout_ms: timeout }));
  } catch (error) { fail(error); }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main().catch((error) => { console.error(String(error)); process.exitCode = 1; });
