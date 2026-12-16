import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {workerBudget} from './battery-run.mjs';
import {nativeClassicBudget} from './ranges-classic-worker.mjs';
import {npmClassicBudget} from './npm-classic-worker.mjs';
import {gitBlobHash} from './generated-window.mjs';
import {RANGE_LONG_FIXTURES,reviewedRangeOuterBudget} from './next50-range-budgets.mjs';
const root=process.env.WPT_ROOT;
test('reviewed outer limits let unchanged inner limits report completion',()=>{
  for(const source of Object.keys(RANGE_LONG_FIXTURES)){
    const row={source,url:'/'+source,metadata:[{timeout:'long'}]};
    assert.equal(workerBudget({script:'npm-classic-worker.mjs'},row),npmClassicBudget(source)+5000);
    assert.equal(workerBudget({script:'ranges-classic-worker.mjs'},row),nativeClassicBudget(source)+5000);
    assert.equal(reviewedRangeOuterBudget({script:'foreign.mjs'},row),null);
    assert.equal(reviewedRangeOuterBudget({script:'npm-classic-worker.mjs'},{...row,url:row.url+'?other'}),null);
    assert.equal(reviewedRangeOuterBudget({script:'npm-classic-worker.mjs'},{...row,metadata:[]}),null);
    assert.equal(reviewedRangeOuterBudget({script:'npm-classic-worker.mjs'},{...row,metadata:[{timeout:'short'}]}),null);
  }
  assert.equal(reviewedRangeOuterBudget({script:'npm-classic-worker.mjs'},{source:'dom/ranges/Range-selectNode.html',url:'/dom/ranges/Range-selectNode.html'}),null);
  assert.equal(reviewedRangeOuterBudget({script:'npm-classic-worker.mjs'},{source:'dom/ranges/unknown.html',url:'/dom/ranges/unknown.html'}),null);
});
test('upstream long metadata and bytes match the reviewed budget pins',{skip:!root},()=>{
  for(const [file,pin]of Object.entries(RANGE_LONG_FIXTURES)){
    const bytes=readFileSync(root+'/'+file);
    assert.equal(gitBlobHash(bytes),pin.gitBlob);
    assert.equal(createHash('sha256').update(bytes).digest('hex'),pin.sha256);
    assert.match(bytes.toString('utf8'),/<meta name=timeout content=long>/);
  }
});
