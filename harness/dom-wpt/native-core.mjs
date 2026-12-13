import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { readFileSync, realpathSync } from 'node:fs';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

export function compare(native, control) {
  const expected = new Map(control.map(row => [row.name, row.status]));
  if (expected.size !== control.length || native.length !== expected.size) throw new Error('incompatible control cases');
  return native.map(row => {
    if (!expected.has(row.name)) throw new Error(`missing control case: ${row.name}`);
    const chrome = expected.get(row.name);
    expected.delete(row.name);
    return { name: row.name, native: row.status, chrome, matches: row.status === chrome };
  });
}

async function chromeControl(executable, playwright) {
  const require = createRequire(resolve(playwright, 'package.json'));
  const { chromium } = require('playwright-core');
  const browser = await chromium.launch({ executablePath: executable, headless: true });
  try {
    const page = await browser.newPage();
    const results = await page.evaluate(() => {
      const main = document.createElement('main');
      document.body.appendChild(main);
      const first = document.createElement('div'), second = document.createElement('span');
      main.appendChild(first); main.appendChild(second);
      const appended = main.childNodes.length === 2 && main.childNodes[0] === first && main.childNodes[1] === second && first.parentNode === main && second.parentNode === main;
      main.insertBefore(second, first);
      const reordered = main.childNodes.length === 2 && main.childNodes[0] === second && main.childNodes[1] === first && first.parentNode === main && second.parentNode === main;
      const fragment = document.createDocumentFragment(), a = document.createElement('a'), b = document.createElement('b');
      fragment.appendChild(a); fragment.appendChild(b); main.insertBefore(fragment, first);
      const fragmentInserted = main.childNodes.length === 4 && main.childNodes[0] === second && main.childNodes[1] === a && main.childNodes[2] === b && main.childNodes[3] === first && fragment.childNodes.length === 0 && a.parentNode === main && b.parentNode === main;
      main.removeChild(a);
      const removed = a.parentNode === null && main.childNodes.length === 3 && main.childNodes[0] === second && main.childNodes[1] === b && main.childNodes[2] === first;
      const siblingLinks = b.previousSibling === second && b.nextSibling === first && second.previousSibling === null && first.nextSibling === null;
      main.insertBefore(b, b);
      const selfInsert = main.childNodes.length === 3 && main.childNodes[0] === second && main.childNodes[1] === b && main.childNodes[2] === first;
      main.appendChild(second);
      const movedToEnd = main.childNodes.length === 3 && main.childNodes[0] === b && main.childNodes[1] === first && main.childNodes[2] === second;
      const other = document.createElement('aside'); other.appendChild(b);
      const movedParent = main.childNodes.length === 2 && main.childNodes[0] === first && main.childNodes[1] === second && other.childNodes.length === 1 && other.firstChild === b && b.parentNode === other;
      other.setAttribute('data-x', 'one'); other.setAttribute('data-x', 'two');
      const attributeUpdate = other.getAttribute('data-x') === 'two';
      other.removeAttribute('data-x'); const attributeRemove = other.getAttribute('data-x') === null;
      other.textContent = 'new text'; const textReplacement = other.textContent === 'new text' && b.parentNode === null;
      const fragment2 = document.createDocumentFragment(), c = document.createElement('i');
      fragment2.appendChild(c); main.appendChild(fragment2);
      const fragmentAppend = fragment2.childNodes.length === 0 && c.parentNode === main && main.childNodes.length === 3 && main.childNodes[0] === first && main.childNodes[1] === second && main.childNodes[2] === c;
      return [['siblings track tree order', siblingLinks], ['insertBefore self preserves order', selfInsert], ['append existing child moves to end', movedToEnd], ['append moves child between parents', movedParent], ['setAttribute replaces value', attributeUpdate], ['removeAttribute removes value', attributeRemove], ['textContent replaces and detaches children', textReplacement], ['append transfers fragment children', fragmentAppend], ['append children preserves order and parents', appended], ['insertBefore moves an existing child', reordered], ['insertBefore transfers fragment children', fragmentInserted], ['removeChild detaches a child', removed]].map(([name, pass]) => ({ name, status: pass ? 'pass' : 'fail' }));
    });
    return { version: browser.version(), results };
  } finally { await browser.close(); }
}

async function cli(args) {
  const index = args.indexOf('--probe');
  if (index < 0 || !args[index + 1]) throw new Error('Usage: node harness/dom-wpt/native-core.mjs --probe /path/to/native_dom_probe [--chrome path --playwright path]');
  const path = realpathSync(args[index + 1]);
  const run = spawnSync(path, [], { encoding: 'utf8', timeout: 10000 });
  if (run.error || run.status !== 0) throw new Error(run.error?.message || run.stderr || `exit ${run.status}`);
  const native = JSON.parse(run.stdout);
  if (native.engine !== 'Rust native core' || !Array.isArray(native.results) || !native.results.length) throw new Error('invalid native-core probe output');
  const chromeIndex = args.indexOf('--chrome'), playwrightIndex = args.indexOf('--playwright');
  if ((chromeIndex < 0) !== (playwrightIndex < 0)) throw new Error('--chrome and --playwright must be supplied together');
  let control = null, comparison = null;
  if (chromeIndex >= 0) {
    const chrome = realpathSync(args[chromeIndex + 1]);
    const hash = createHash('sha256').update(readFileSync(chrome)).digest('hex');
    if (hash !== '61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97') throw new Error('Chrome executable does not match the repository 158 pin');
    control = await chromeControl(chrome, realpathSync(args[playwrightIndex + 1]));
    comparison = compare(native.results, control.results);
  }
  console.log(JSON.stringify({ ...native, probeSha256: createHash('sha256').update(readFileSync(path)).digest('hex'),
    probeNote: 'Build source identity must be verified separately.', wpt: { outcome: 'unsupported', reason: 'Rust core has no JavaScript WPT execution host; these are independent spec-derived Rust API probes.' },
    chrome: control, comparison }, null, 2));
  if (native.results.some(row => row.status !== 'pass') || comparison?.some(row => !row.matches)) process.exitCode = 1;
}
if (process.argv[1] && fileURLToPath(import.meta.url) === realpathSync(process.argv[1])) await cli(process.argv.slice(2));
