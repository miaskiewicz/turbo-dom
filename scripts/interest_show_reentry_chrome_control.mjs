// Localhost-free control for the reviewed desktop Stable binary; never overwrites evidence.
import { createHash } from 'node:crypto';
import { closeSync, createReadStream, existsSync, openSync, readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

const here = dirname(fileURLToPath(import.meta.url));
const { values } = parseArgs({ options: { chrome: { type: 'string' }, out: { type: 'string' } } });
if (!values.chrome || !values.out) throw Error('Pass --chrome and --out');
const PIN = Object.freeze({
  channel: 'Stable', platform: 'darwin-arm64', version: '158.0.8127.88', v8: '15.8.62.31',
  executableSha256: '61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97',
  probeSha256: 'c9cd470be3362e715e6424d7417a123863e15fe3b1b322b33353da4c375fa617',
});
if (`${process.platform}-${process.arch}` !== PIN.platform) throw Error('Unexpected platform');
const playwrightCore = process.env.PLAYWRIGHT_CORE;
if (!playwrightCore) throw Error('Set PLAYWRIGHT_CORE to the reviewed local package');
const require = createRequire(import.meta.url);
const { chromium } = require(playwrightCore);
const playwrightVersion = require(join(playwrightCore, 'package.json')).version;
const probePath = join(here, 'interest_show_reentry_probe.js');
const probe = readFileSync(probePath, 'utf8');
const collector = readFileSync(fileURLToPath(import.meta.url));
const sha = data => createHash('sha256').update(data).digest('hex');
if (sha(probe) !== PIN.probeSha256) throw Error('Probe source hash changed');
async function fileSha(path) {
  const hash = createHash('sha256');
  for await (const chunk of createReadStream(path)) hash.update(chunk);
  return hash.digest('hex');
}
const output = resolve(values.out);
if (existsSync(output)) throw Error(`Refusing to overwrite ${output}`);
const executable = resolve(values.chrome);
const executableSha256 = await fileSha(executable);
if (executableSha256 !== PIN.executableSha256) throw Error(`Chrome executable SHA256 mismatch: ${executableSha256}`);
const launchArgs = ['--use-mock-keychain', '--password-store=basic'];
const browser = await chromium.launch({ executablePath: executable, headless: true, args: launchArgs });
try {
  if (browser.version() !== PIN.version) throw Error(`Unexpected Chrome version ${browser.version()}`);
  const page = await browser.newPage();
  await page.route('**/*', route => route.abort());
  const cdp = await page.context().newCDPSession(page);
  const runtime = await cdp.send('Browser.getVersion');
  if (runtime.product !== `Chrome/${PIN.version}` || runtime.jsVersion !== PIN.v8) throw Error(`Unexpected runtime identity ${JSON.stringify(runtime)}`);
  const result = await Promise.race([
    page.evaluate(probe),
    new Promise((_, reject) => setTimeout(() => reject(Error('Interest probe timed out')), 20_000)),
  ]);
  if (!result?.featureObserved || result.baseline.kind !== 'return' || result.baseline.value.source !== true || result.baseline.value.oldTarget !== true || result.baseline.value.newTarget !== false) {
    throw Error(`Interest feature/control unavailable: ${JSON.stringify(result)}`);
  }
  const expected = ['retargetConnected', 'disconnectOnly', 'retargetDisconnect', 'removeTarget', 'preventDefault'];
  if (Object.keys(result.cases ?? {}).length !== expected.length) throw Error('Reentry case floor failed');
  for (const name of expected) {
    const row = result.cases[name];
    if (!row || row.events < 1 || row.cancelable !== true || row.during?.kind !== 'return' || row.afterShow?.kind !== 'return' || row.afterBlur?.kind !== 'return') {
      throw Error(`Reentry case did not execute: ${name} ${JSON.stringify(row)}`);
    }
  }
  if (result.cases.retargetConnected.afterShow.value.interestFor !== 'new' ||
      result.cases.disconnectOnly.afterShow.value.invConnected !== false ||
      result.cases.retargetDisconnect.afterShow.value.interestFor !== 'new' ||
      result.cases.retargetDisconnect.afterShow.value.invConnected !== false ||
      result.cases.removeTarget.afterShow.value.oldConnected !== false ||
      result.cases.preventDefault.defaultPrevented !== true) {
    throw Error(`Reentry mutation controls failed: ${JSON.stringify(result.cases)}`);
  }
  const fd = openSync(output, 'wx');
  try {
    writeFileSync(fd, `${JSON.stringify({
      channel: PIN.channel, platform: PIN.platform, browser: browser.version(), v8: runtime.jsVersion,
      product: runtime.product, userAgent: runtime.userAgent, playwrightCore: playwrightVersion,
      headless: true, launchArgs, executableSha256,
      probe: basename(probePath), probeSha256: sha(probe),
      collector: basename(fileURLToPath(import.meta.url)), collectorSha256: sha(collector),
      capturedAtUtc: new Date().toISOString(), result,
    }, null, 2)}\n`);
  } finally { closeSync(fd); }
  console.log(output);
} finally { await browser.close(); }
