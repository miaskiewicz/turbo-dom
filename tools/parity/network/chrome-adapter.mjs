#!/usr/bin/env node
// Capture one exact pinned Chrome navigation using the local receiver.
import { createHash, X509Certificate } from 'node:crypto';
import { openSync, closeSync, readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { spawn, execFileSync } from 'node:child_process';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { resolve } from 'node:path';
import { parseArgs } from 'node:util';

const root = fileURLToPath(new URL('../../../', import.meta.url));
const sha = data => createHash('sha256').update(data).digest('hex');
export function verifyPin(pin, binary, version) {
  if (pin.channel !== 'Stable' || pin.platform !== 'mac-arm64' || sha(binary) !== pin.executable_sha256 || version !== `Google Chrome for Testing ${pin.version}`) throw Error('Chrome binary or Stable pin mismatch');
}
export function verifyRuntime(pin, runtime) {
  if (runtime.product !== `Chrome/${pin.version}` || runtime.jsVersion !== pin.v8_version) throw Error('Chrome runtime mismatch');
}

async function main() {
  const { values } = parseArgs({ options: { chrome: { type: 'string' }, cert: { type: 'string' }, key: { type: 'string' }, out: { type: 'string' }, wire: { type: 'string' } } });
  if (!values.chrome || !values.cert || !values.key || !values.out || !values.wire) throw Error('require --chrome --cert --key --out --wire');
  if (!process.env.PLAYWRIGHT_CORE) throw Error('set PLAYWRIGHT_CORE to a reviewed local module');
  const pin = JSON.parse(readFileSync(resolve(root, 'scripts/agent/chrome-oracle-pin.json')));
  const chrome = resolve(values.chrome), cert = readFileSync(values.cert);
  if (process.platform !== 'darwin' || process.arch !== 'arm64') throw Error('pinned Chrome requires macOS arm64');
  const revision = execFileSync('git', ['rev-parse', 'HEAD'], { cwd: root, encoding: 'utf8' }).trim();
  if (execFileSync('git', ['status', '--porcelain'], { cwd: root, encoding: 'utf8' }).trim()) throw Error('commit checkout before recording');
  verifyPin(pin, readFileSync(chrome), execFileSync(chrome, ['--version'], { encoding: 'utf8' }).trim());
  const certificate = new X509Certificate(cert);
  const spki = createHash('sha256').update(certificate.publicKey.export({ type: 'spki', format: 'der' })).digest('base64');
  const out = openSync(values.out, 'wx', 0o600);
  const adapterHash = sha(readFileSync(new URL(import.meta.url)));
  const receiver = fileURLToPath(new URL('./loopback.mjs', import.meta.url));
  const receiverHash = sha(readFileSync(receiver));
  const require = createRequire(import.meta.url), { chromium } = require(process.env.PLAYWRIGHT_CORE);
  const playwrightVersion = require(resolve(process.env.PLAYWRIGHT_CORE, 'package.json')).version;
  let browser, child;
  try {
    child = spawn(process.execPath, [receiver, '--cert', values.cert, '--key', values.key, '--out', values.wire], { stdio: ['ignore', 'pipe', 'pipe'] });
    let stderr = ''; child.stderr.on('data', data => { stderr += data; });
    const exited = new Promise((resolveExit, reject) => { child.once('error', reject); child.once('exit', code => resolveExit(code)); });
    const ready = await new Promise((resolveReady, reject) => {
      let buffer = ''; child.stdout.on('data', data => { buffer += data; if (buffer.includes('\n')) { try { resolveReady(JSON.parse(buffer.split('\n')[0])); } catch (error) { reject(error); } } });
      child.once('exit', code => reject(Error(`receiver exited ${code}: ${stderr}`)));
    });
    if (ready.host !== '127.0.0.1' || !Number.isInteger(ready.port)) throw Error('unexpected listener');
    const flags = [`--ignore-certificate-errors-spki-list=${spki}`, '--proxy-server=127.0.0.1:9', '--proxy-bypass-list=127.0.0.1', '--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE localhost, EXCLUDE 127.0.0.1', '--disable-background-networking'];
    browser = await chromium.launch({ executablePath: chrome, headless: true, args: flags });
    const runtime = await (await browser.newBrowserCDPSession()).send('Browser.getVersion');
    verifyRuntime(pin, runtime);
    if (browser.version() !== pin.version) throw Error('browser version mismatch');
    const context = await browser.newContext({ serviceWorkers: 'block' });
    const page = await context.newPage();
    const url = `https://127.0.0.1:${ready.port}/parity`;
    await page.route('**/*', route => route.request().url() === url ? route.continue() : route.abort());
    const response = await page.goto(url, { waitUntil: 'commit', timeout: 10000 });
    if (!response || response.status() !== 200 || await exited !== 0) throw Error('loopback request failed');
    const wire = readFileSync(values.wire), observed = JSON.parse(wire);
    if (!observed.ok || observed.collector_sha256 !== receiverHash || observed.certificate_spki_sha256 !== Buffer.from(spki, 'base64').toString('hex')) throw Error('receiver identity mismatch');
    if (sha(readFileSync(new URL(import.meta.url))) !== adapterHash || sha(readFileSync(receiver)) !== receiverHash) throw Error('source changed during capture');
    if (execFileSync('git', ['rev-parse', 'HEAD'], { cwd: root, encoding: 'utf8' }).trim() !== revision || execFileSync('git', ['status', '--porcelain'], { cwd: root, encoding: 'utf8' }).trim()) throw Error('checkout changed during recording');
    const receipt = { schema: 1, kind: 'chrome', scenario: 'https-get-parity-v1', method: 'GET', path: '/parity', host: '127.0.0.1', port: ready.port, alpn: 'h2', trust: 'spki-exception', source_revision: revision, binary_sha256: pin.executable_sha256, version: pin.version, runtime, adapter_sha256: adapterHash, receiver_sha256: receiverHash, wire_sha256: sha(wire), certificate_spki_sha256: observed.certificate_spki_sha256, certificate_der_sha256: observed.certificate_der_sha256, flags, playwright_version: playwrightVersion, timestamp_utc: new Date().toISOString() };
    writeFileSync(out, JSON.stringify(receipt, null, 2) + '\n');
  } catch (error) { writeFileSync(out, JSON.stringify({ ok: false, error: String(error) }) + '\n'); throw error; }
  finally { if (browser) await browser.close(); if (child && child.exitCode === null) child.kill(); closeSync(out); }
}
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main().catch(error => { console.error(String(error)); process.exitCode = 1; });
