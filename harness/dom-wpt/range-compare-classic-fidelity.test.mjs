import { createHash } from 'node:crypto';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { nativeClassicPlan, runClassicProbe } from './ranges-classic-worker.mjs';

const source = 'dom/ranges/Range-compareBoundaryPoints.html';
const namesSha256 = '937816346dcadadd7c5c4068104e8b98efe13b6ea634f372dcb130d641c6610d';
const root = process.env.WPT_CHECKOUT;
const probe = process.env.WPT_CLASSIC_PROBE;

function checkRows(result) {
  assert.equal(result.complete?.status, 0);
  assert.equal(result.results.length, 9313);
  assert.equal(createHash('sha256').update(JSON.stringify(result.results.map(row => row.name))).digest('hex'), namesSha256);
}

test('native Range comparison fixture detects broken comparison paths', { skip: !root || !probe }, () => {
  const baseline = runClassicProbe(nativeClassicPlan(root, source), probe);
  checkRows(baseline);
  assert.equal(baseline.results.filter(row => row.status !== 0).length, 0);
  for (const [label, body] of [
    ['start-to-start', 'const result=original.call(this,how,other);return Number(how)===0?0:result'],
    ['start-to-end', 'const result=original.call(this,how,other);return Number(how)===1?0:result'],
    ['end-to-end', 'const result=original.call(this,how,other);return Number(how)===2?0:result'],
    ['end-to-start', 'const result=original.call(this,how,other);return Number(how)===3?0:result'],
    ['invalid how', 'try{return original.call(this,how,other)}catch(error){if(error.name==="NotSupportedError")return 0;throw error}'],
    ['different roots', 'try{return original.call(this,how,other)}catch(error){if(error.name==="WrongDocumentError")return 0;throw error}'],
  ]) {
    const plan = nativeClassicPlan(root, source);
    const fault = `(()=>{const original=Range.prototype.compareBoundaryPoints;Range.prototype.compareBoundaryPoints=function(how,other){${body}}})();`;
    plan.scripts.splice(plan.scripts.length - 1, 0, fault);
    const broken = runClassicProbe(plan, probe);
    checkRows(broken);
    assert.ok(broken.results.some(row => row.status === 1), label);
    assert.ok(broken.results.every(row => row.status === 0 || row.status === 1), label);
  }
});
