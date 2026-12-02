import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import test from 'node:test';

test('native CSS capture indexes shadow owners without repeated root scans', () => {
  const result = execFileSync(process.execPath, [new URL('./helpers/css-capture-shadow-scaling-child.mjs', import.meta.url).pathname], {encoding: 'utf8'});
  assert.deepEqual(JSON.parse(result).sizes, [16, 32, 64]);
});
