import { createHash } from 'node:crypto';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { nativeClassicPlan, runClassicProbe } from './ranges-classic-worker.mjs';

const source = 'dom/nodes/Node-compareDocumentPosition.html';
const namesSha256 = '541c465e69861289600820358d17235e435222e554f91a2463d810ace9567870';
const root = process.env.WPT_CHECKOUT;
const probe = process.env.WPT_CLASSIC_PROBE;

function checkRows(result) {
  assert.equal(result.complete?.status, 0);
  assert.equal(result.results.length, 1444);
  assert.equal(createHash('sha256').update(JSON.stringify(result.results.map(row => row.name))).digest('hex'), namesSha256);
}

test('native position fixture detects three broken provider paths', { skip: !root || !probe }, () => {
  const baseline = runClassicProbe(nativeClassicPlan(root, source), probe);
  checkRows(baseline);
  assert.equal(baseline.results.filter(row => row.status !== 0).length, 0);
  for (const [label, condition] of [
    ['disconnected', 'result & 1'],
    ['ancestor', 'result & 24'],
    ['ordered sibling', 'result && !(result & 25)'],
  ]) {
    const plan = nativeClassicPlan(root, source);
    const fault = `(()=>{const original=Node.prototype.compareDocumentPosition;Node.prototype.compareDocumentPosition=function(other){const result=original.call(this,other);return (${condition})?0:result}})();`;
    plan.scripts.splice(plan.scripts.length - 1, 0, fault);
    const broken = runClassicProbe(plan, probe);
    checkRows(broken);
    assert.ok(broken.results.some(row => row.status === 1), label);
    assert.ok(broken.results.every(row => row.status === 0 || row.status === 1), label);
  }
});
