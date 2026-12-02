import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { createContext, runInContext } from 'node:vm';
import { test } from 'node:test';

const input = JSON.parse(readFileSync(new URL('./live-mutation-input.json', import.meta.url)));
const probe = readFileSync(new URL('./live-mutation-probe.js', import.meta.url), 'utf8');
test('shared probe uses all required phases and rejects unknown or missing targets', () => {
  const target = { style: {}, setAttribute(name, value) { assert.equal(name, 'style'); this.attribute = value; }, remove() { this.removed = true; } };
  const appended = [];
  const document = { getElementById(id) { return id === 'target' ? target : null; }, createElement() { return { setAttribute(name, value) { this[name] = value; } }; }, body: { appendChild(element) { appended.push(element); } } };
  const context = createContext({ document }); runInContext(probe, context);
  for (const phase of input.phases) context.__parityMutate(phase);
  assert.equal(target.style.width, '25px'); assert.ok(target.attribute.includes('left:35px'));
  assert.equal(target.removed, true); assert.equal(appended.length, 2); assert.equal(appended[0].id, 'sibling');
  assert.throws(() => context.__parityMutate('unknown'));
  document.getElementById = () => null; assert.throws(() => context.__parityMutate('baseline'));
});
