import { test } from 'node:test';
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { validateCodeMarkers, validateDeviations } from '../harness/dom-wpt/deviations.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');

test('documented DOM standard deviations have exact Chrome evidence', () => {
  const registry = JSON.parse(readFileSync(resolve(root, 'harness/dom-wpt/deviations.json'), 'utf8'));
  validateDeviations(root, registry);
  validateCodeMarkers(root, registry);
});
