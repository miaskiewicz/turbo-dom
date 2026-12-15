import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, mkdtempSync, writeFileSync, rmSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { join } from 'node:path';
import { tmpdir } from 'node:os';

function checkedOracle() {
  const oracle = readFileSync(new URL('./formdata-host-chrome158.json', import.meta.url));
  assert.equal(createHash('sha256').update(oracle).digest('hex'), '1c8d80e708c724a9f2415d6561be77d93f363f12255471a70780edc923b78ed4');
  const chrome = JSON.parse(oracle);
  assert.deepEqual(chrome.cases.map(row => row.name), ['basic', 'edge']);
  assert.equal(chrome.chromeSha256, '61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');
  const sources = new Map();
  for (const row of chrome.cases) {
    const source = readFileSync(new URL(`./formdata-host-${row.name}-probe.js`, import.meta.url));
    assert.equal(createHash('sha256').update(source).digest('hex'), row.probeSha256);
    sources.set(row.name, source.toString('utf8'));
  }
  return {chrome, sources};
}

test('experimental File host evidence is source-pinned', () => { checkedOracle(); });

// The standalone host is opt-in. Passing this limited comparison does not certify it.
test('experimental File and FormData host matches selected Chrome controls', {skip: !process.env.WPT_DOCUMENT_PROBE}, () => {
  const {chrome, sources} = checkedOracle();
  const dir = mkdtempSync(join(tmpdir(), 'formdata-host-controls-'));
  try {
    const html = join(dir, 'fixture.html'), script = join(dir, 'probe.js');
    writeFileSync(html, '<!doctype html><body></body>');
    for (const row of chrome.cases) {
      const source = sources.get(row.name);
      writeFileSync(script, source + '\n(async()=>JSON.stringify(await probe(document)))()');
      const run = spawnSync(process.env.WPT_DOCUMENT_PROBE, [script, html, '--experimental-file-host'], {encoding:'utf8', timeout:12000});
      assert.equal(run.status, 0, run.stderr);
      assert.match(run.stderr, /turbo-dom-wpt-experimental-file-host-v1/);
      assert.deepEqual(JSON.parse(run.stdout), row.result, row.name);
    }
  } finally { rmSync(dir, {recursive:true, force:true}); }
});
