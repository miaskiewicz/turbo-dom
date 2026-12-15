import { createHash } from 'node:crypto';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { nativeClassicPlan, runClassicProbe } from './ranges-classic-worker.mjs';

const source = 'dom/ranges/Range-set.html';
const namesSha256 = 'c3a480b09c4ec2ac53f5eaa2479e4f5526120009a26ad37e29184235402b83d8';
const root = process.env.WPT_CHECKOUT;
const probe = process.env.WPT_CLASSIC_PROBE;

function checkRows(result) {
  assert.equal(result.complete?.status, 0);
  assert.equal(result.results.length, 10920);
  assert.equal(createHash('sha256').update(JSON.stringify(result.results.map(row => row.name))).digest('hex'), namesSha256);
}

test('native Range-set fixture detects broken boundary methods', { skip: !root || !probe }, () => {
  const baseline = runClassicProbe(nativeClassicPlan(root, source), probe);
  checkRows(baseline);
  assert.equal(baseline.results.filter(row => row.status !== 0).length, 0);
  for (const method of ['setStart', 'setEnd']) {
    const plan = nativeClassicPlan(root, source);
    // Leave fixture setup alone; break only clones used by its assertions.
    const fault = `(()=>{const clones=new WeakSet,clone=Range.prototype.cloneRange,original=Range.prototype.${method};Range.prototype.cloneRange=function(){const r=clone.call(this);clones.add(r);return r};Range.prototype.${method}=function(...args){if(clones.has(this))return;return original.apply(this,args)}})();`;
    plan.scripts.splice(plan.scripts.length - 1, 0, fault);
    const broken = runClassicProbe(plan, probe);
    checkRows(broken);
    assert.ok(broken.results.some(row => row.status === 1), method);
    assert.ok(broken.results.every(row => row.status === 0 || row.status === 1), method);
  }
  const plan = nativeClassicPlan(root, source);
  plan.scripts.splice(plan.scripts.length - 1, 0, `(()=>{const original=Range.prototype.comparePoint;Range.prototype.comparePoint=function(...args){original.apply(this,args);return 0}})();`);
  const broken = runClassicProbe(plan, probe);
  checkRows(broken);
  assert.ok(broken.results.some(row => row.status === 1), 'comparePoint');
  assert.ok(broken.results.every(row => row.status === 0 || row.status === 1), 'comparePoint');
});
