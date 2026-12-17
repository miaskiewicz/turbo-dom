// Run from the repository root with the pinned Chrome for Testing executable.
const fs = require('node:fs');
const { createHash } = require('node:crypto');
const { chromium } = require(process.env.PLAYWRIGHT_CORE || 'playwright-core');
const sha = value => createHash('sha256').update(value).digest('hex');
const executablePath = process.argv[2];
const path = 'scripts/text-decoder-fatal-chrome.cjs';
const probePath = 'crates/turbo-dom-browser-env/src/text_decoder_fatal_probe.js';

async function collect() {
  const chromeExecutableSha256 = sha(fs.readFileSync(executablePath));
  if (chromeExecutableSha256 !== '61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97')
    throw Error('Expected the pinned Chrome 158 binary');
  const launch = { headless: true, args: ['--use-mock-keychain', '--password-store=basic'] };
  const browser = await chromium.launch({ executablePath, ...launch });
  try {
    const chromeVersion = browser.version();
    if (chromeVersion !== '158.0.8127.88') throw Error('Chrome version mismatch');
    const page = await browser.newPage();
    const probe = fs.readFileSync(probePath, 'utf8');
    const chromeObserved = JSON.parse(await page.evaluate(probe));
    const id = 'text-decoder-fatal-reset';
    const standardExpected = [];
    // After a fatal error the next call starts a new decoder and BOM check.
    for (let i = 0; i < 2; i++) {
      for (let split = 2; split <= 5; split++) standardExpected.push(['A', 'TypeError', 'C']);
      for (const [prefix, ignored] of [['', ''], ['A', 'A'], ['', '\uFEFF']]) {
        standardExpected.push([prefix, 'TypeError', '', 'C'], [ignored, 'TypeError', '', '\uFEFFC']);
      }
      standardExpected.push(['TypeError', 'TypeError'], ['TypeError', 'TypeError'],
        ['', '\u{10000}C'], ['TypeError'], ['A', 'TypeError', 'TypeError', 'D']);
    }
    standardExpected.push(['TypeError', 'A']);
    const control = {
      schema: 1, chromeVersion, chromeExecutableSha256, launch,
      collector: {path, sha256: sha(fs.readFileSync(path))},
      probe: {path: probePath, sha256: sha(probe)},
      controls: [{id, test:{kind:'direct', id}, standardExpected, chromeObserved}],
    };
    process.stdout.write(JSON.stringify(control, null, 2) + '\n');
  } finally { await browser.close(); }
}
collect().catch(error => { console.error(error); process.exitCode = 1; });
