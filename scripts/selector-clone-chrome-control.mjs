// Offline selector-call oracle. Run only with the reviewed desktop Stable binary.
import { createHash } from 'node:crypto';
import { createReadStream, readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

const here = dirname(fileURLToPath(import.meta.url));
const { values } = parseArgs({ options: {
  chrome: { type: 'string' }, out: { type: 'string' },
  version: { type: 'string' }, v8: { type: 'string' },
  sha256: { type: 'string' },
} });
for (const key of ['chrome', 'out', 'version', 'v8', 'sha256']) {
  if (!values[key]) throw Error(`Pass --${key}`);
}
if (!/^[0-9a-f]{64}$/i.test(values.sha256)) throw Error('Expected executable SHA256');
const playwrightCore = process.env.PLAYWRIGHT_CORE;
if (!playwrightCore) throw Error('Set PLAYWRIGHT_CORE to the reviewed local package');
const require = createRequire(import.meta.url);
const { chromium } = require(playwrightCore);
const playwrightVersion = require(join(playwrightCore, 'package.json')).version;
const probePath = join(here, 'selector-clone-probe.js');
const probe = readFileSync(probePath, 'utf8');
const collector = readFileSync(fileURLToPath(import.meta.url));
const sha = (data) => createHash('sha256').update(data).digest('hex');
async function fileSha(path) {
  const hash = createHash('sha256');
  for await (const chunk of createReadStream(path)) hash.update(chunk);
  return hash.digest('hex');
}
const executable = resolve(values.chrome);
const executableSha256 = await fileSha(executable);
if (executableSha256 !== values.sha256.toLowerCase()) {
  throw Error(`Chrome executable SHA256 mismatch: ${executableSha256}`);
}
const launchArgs = ['--use-mock-keychain', '--password-store=basic'];
const browser = await chromium.launch({ executablePath: executable, headless: true, args: launchArgs });
try {
  if (browser.version() !== values.version) {
    throw Error(`Expected Stable Chrome ${values.version}, got ${browser.version()}`);
  }
  const page = await browser.newPage();
  await page.route('**/*', (route) => route.abort());
  const cdp = await page.context().newCDPSession(page);
  const runtime = await cdp.send('Browser.getVersion');
  if (runtime.product !== `Chrome/${values.version}` || runtime.jsVersion !== values.v8) {
    throw Error(`Unexpected runtime identity: ${JSON.stringify(runtime)}`);
  }
  const result = await page.evaluate(probe);
  writeFileSync(resolve(values.out), `${JSON.stringify({
    channel: 'Stable', platform: `${process.platform}-${process.arch}`,
    browser: browser.version(), v8: runtime.jsVersion,
    product: runtime.product, userAgent: runtime.userAgent,
    playwrightCore: playwrightVersion, headless: true, launchArgs,
    executableSha256,
    probe: basename(probePath), probeSha256: sha(probe),
    collector: basename(fileURLToPath(import.meta.url)), collectorSha256: sha(collector),
    capturedAtUtc: new Date().toISOString(), result,
  }, null, 2)}\n`, { flag: 'wx' });
  console.log(values.out);
} finally {
  await browser.close();
}
