import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync, existsSync, statSync} from 'node:fs';
import {dirname, isAbsolute, resolve, sep} from 'node:path';
import {fileURLToPath} from 'node:url';

const dir = resolve(fileURLToPath(new URL('../../docs/evidence/dom-conformance-v0.8.11/host-certification/', import.meta.url)));

test('linked partial host audit evidence exists', () => {
  const ledger = JSON.parse(readFileSync(resolve(dir, 'first-run-variant-ledger-7c1e.json'), 'utf8'));
  assert.equal(ledger.variants.length, 401);
  for (const variant of ledger.variants) {
    if (!variant.auditEvidence) continue;
    const path = variant.auditEvidence.split(' ')[0];
    assert.ok(path.endsWith('/README.md') && !isAbsolute(path), variant.source);
    const target = resolve(dir, path);
    assert.ok(target.startsWith(dir + sep) && dirname(target) !== dir && existsSync(target) && statSync(target).isFile(), `${variant.source}: ${path}`);
  }
});
