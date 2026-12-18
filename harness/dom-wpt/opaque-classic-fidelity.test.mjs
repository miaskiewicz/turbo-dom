import { test } from 'node:test';
import assert from 'node:assert/strict';
import { nativeClassicPlan, runClassicProbe } from './ranges-classic-worker.mjs';

const source = 'dom/ranges/tentative/OpaqueRange-unsupported-elements.html';
const name = 'createValueRange throws NotSupportedError for unsupported input types.';
const types = ['hidden', 'email', 'date', 'time', 'datetime-local', 'number', 'range', 'color', 'checkbox', 'radio', 'file', 'submit', 'image', 'reset', 'button'];
const root = process.env.WPT_CHECKOUT;
const probe = process.env.WPT_CLASSIC_PROBE;

test('native opaque fixture detects a broken provider for each unsupported type', { skip: !root || !probe }, () => {
  const baseline = nativeClassicPlan(root, source);
  const result = runClassicProbe(baseline, probe);
  assert.equal(result.complete?.status, 0);
  assert.deepEqual(result.results.map(({name, status}) => ({name, status})), [{name, status: 0}]);
  for (const type of types) {
    const plan = nativeClassicPlan(root, source);
    const fault = `(()=>{const original=HTMLInputElement.prototype.createValueRange;HTMLInputElement.prototype.createValueRange=function(...args){if(this.type===${JSON.stringify(type)})return {};return original.apply(this,args)}})();`;
    plan.scripts.splice(plan.scripts.length - 1, 0, fault);
    const broken = runClassicProbe(plan, probe);
    assert.equal(broken.complete?.status, 0, type);
    assert.deepEqual(broken.results.map(({name, status}) => ({name, status})), [{name, status: 1}], type);
    assert.match(broken.results[0].message, new RegExp(`type="${type}"`), type);
  }
});
