import { strict as assert } from 'node:assert';
import { once } from 'node:events';
import { mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import http2 from 'node:http2';
import net from 'node:net';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { spawn, spawnSync } from 'node:child_process';
import tls from 'node:tls';
import { after, before, test } from 'node:test';

const dir = mkdtempSync(join(tmpdir(), 'network-loopback-test-'));
const cert = join(dir, 'cert.pem'), key = join(dir, 'key.pem');
const tool = resolve('tools/parity/network/loopback.mjs');
let count = 0;
before(() => {
  const run = spawnSync('openssl', ['req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-keyout', key, '-out', cert, '-days', '1', '-subj', '/CN=localhost', '-addext', 'subjectAltName=DNS:localhost,IP:127.0.0.1'], { stdio: 'ignore' });
  assert.equal(run.status, 0, 'local test certificate generation');
});
after(() => rmSync(dir, { recursive: true, force: true }));
function launch(extra = []) {
  const out = join(dir, `capture-${++count}.json`);
  const child = spawn(process.execPath, [tool, '--cert', cert, '--key', key, '--out', out, ...extra], { stdio: ['ignore', 'pipe', 'pipe'] });
  let stderr = ''; child.stderr.on('data', data => { stderr += data; });
  const exited = once(child, 'exit').then(([code]) => ({ code, stderr }));
  const ready = new Promise((resolveReady, reject) => {
    let text = '';
    child.stdout.on('data', data => { text += data; if (text.includes('\n')) { try { resolveReady(JSON.parse(text.split('\n')[0])); } catch (e) { reject(e); } } });
    child.on('exit', code => reject(Error(`receiver exited before ready: ${code} ${stderr}`)));
  });
  return { child, out, ready, exited };
}

test('trusted h2 round trip preserves wire settings and redacts sensitive headers', async () => {
  const run = launch(); const { port } = await run.ready;
  const client = http2.connect(`https://127.0.0.1:${port}`, { ca: readFileSync(cert) });
  client.on('error', () => {});
  const req = client.request({ ':path': '/parity', 'authorization': 'secret' });
  req.on('error', () => {}); req.resume(); req.end();
  await once(req, 'end'); client.close();
  assert.equal((await run.exited).code, 0, readFileSync(run.out, 'utf8'));
  const result = JSON.parse(readFileSync(run.out));
  assert.equal(result.ok, true); assert.ok(result.client_hello_hex.startsWith('01'));
  assert.ok(result.h2_frames.some(f => f.type === 4 && Array.isArray(f.settings)));
  assert.ok(result.decoded_headers.some(([key, value]) => key === 'authorization' && value === '<redacted>'));
  assert.equal(JSON.stringify(result).includes('secret'), false);
});

test('untrusted TLS fails closed', async () => {
  const run = launch(); const { port } = await run.ready;
  const socket = tls.connect({ host: '127.0.0.1', port, ALPNProtocols: ['h2'] });
  const [error] = await once(socket, 'error'); assert.ok(error.code);
  assert.notEqual((await run.exited).code, 0);
  assert.equal(JSON.parse(readFileSync(run.out)).ok, false);
});

test('non-h2 ALPN fails closed', async () => {
  const run = launch(); const { port } = await run.ready;
  const socket = tls.connect({ host: '127.0.0.1', port, ca: readFileSync(cert), ALPNProtocols: ['http/1.1'] });
  await new Promise(resolve => { socket.once('error', resolve); socket.once('secureConnect', resolve); });
  assert.notEqual((await run.exited).code, 0);
  assert.equal(JSON.parse(readFileSync(run.out)).ok, false);
});

test('no connection times out and existing output is untouched', async () => {
  const run = launch(['--timeout', '1000']); await run.ready;
  assert.notEqual((await run.exited).code, 0);
  assert.equal(JSON.parse(readFileSync(run.out)).ok, false);
  const existing = join(dir, 'existing.json'); writeFileSync(existing, 'preserved');
  const processResult = spawnSync(process.execPath, [tool, '--cert', cert, '--key', key, '--out', existing]);
  assert.notEqual(processResult.status, 0); assert.equal(readFileSync(existing, 'utf8'), 'preserved');
  const link = join(dir, 'dangling.json'); symlinkSync(join(dir, 'missing'), link);
  const linkResult = spawnSync(process.execPath, [tool, '--cert', cert, '--key', key, '--out', link]);
  assert.notEqual(linkResult.status, 0);
});

test('malformed fragmented TLS handshake fails closed', async () => {
  const run = launch(); const { port } = await run.ready;
  const socket = net.connect(port, '127.0.0.1'); socket.on('error', () => {});
  await once(socket, 'connect');
  socket.write(Buffer.from([22, 3]));
  socket.write(Buffer.from([3, 0, 4, 2, 0, 0, 0]));
  assert.notEqual((await run.exited).code, 0);
  assert.equal(JSON.parse(readFileSync(run.out)).ok, false);
});
