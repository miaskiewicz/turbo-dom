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
  probeSha256: '1b17eb63c9e6662e66f246ecf50024f20eb2fd76a7f3e45f9fc0dbd8c638344f',
});
if (`${process.platform}-${process.arch}` !== PIN.platform) throw Error('Unexpected platform');
const playwrightCore = process.env.PLAYWRIGHT_CORE;
if (!playwrightCore) throw Error('Set PLAYWRIGHT_CORE to the reviewed local package');
const require = createRequire(import.meta.url);
const { chromium } = require(playwrightCore);
const playwrightVersion = require(join(playwrightCore, 'package.json')).version;
const probePath = join(here, 'interest_blur_timing_probe.js');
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
    new Promise((_, reject) => setTimeout(() => reject(Error('Interest probe timed out')), 50_000)),
  ]);
  const names = ['baseline', 'retargetConnected', 'disconnectOnly', 'retargetDisconnect', 'removeTarget', 'preventDefault'];
  if (Object.keys(result?.cases ?? {}).length !== names.length) throw Error('Interest case floor failed');
  for (const name of names) {
    const pair = result.cases[name];
    for (const action of ['blur', 'transfer']) {
      const row = pair?.[action];
      if (!row || row.name !== name || row.action !== action || row.events?.interest !== 1 ||
          row.before?.kind !== 'return' || row.actionResult?.kind !== 'return' ||
          row.computedEnd?.kind !== 'return' || Object.keys(row.checkpoints ?? {}).length !== 5) {
        throw Error(`Timing/event control failed: ${name}.${action} ${JSON.stringify(row)}`);
      }
      for (const time of ['at0', 'at100', 'at300', 'at600', 'at1500']) {
        if (row.checkpoints[time]?.kind !== 'return') throw Error(`Checkpoint failed: ${name}.${action}.${time}`);
      }
    }
  }
  for (const action of ['blur', 'transfer']) {
    const baseline = result.cases.baseline[action].before.value;
    if (baseline.source !== true || baseline.oldTarget !== true || baseline.oldPopover !== true) {
      throw Error(`Interest feature unavailable: ${JSON.stringify(baseline)}`);
    }
    if (result.cases.preventDefault[action].before.value.source !== false) throw Error('preventDefault control failed');
    if (result.cases.retargetConnected[action].before.value.invConnected !== true ||
        result.cases.retargetConnected[action].before.value.oldConnected !== true ||
        result.cases.disconnectOnly[action].before.value.invConnected !== false ||
        result.cases.retargetDisconnect[action].before.value.invConnected !== false ||
        result.cases.removeTarget[action].before.value.oldConnected !== false) throw Error('Mutation control failed');
  }
  if (result.cases.baseline.transfer.checkpoints.at0.value.activeElement !== 'transfer') throw Error('Focus-transfer control failed');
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
