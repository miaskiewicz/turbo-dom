import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {preflightNext50Range,RANGE_PREFLIGHT_BLOBS} from './next50-range-preflight.mjs';
import {unsupportedCapability} from './battery-run.mjs';

const root=process.env.WPT_ROOT??process.env.WPT_TEST_ROOT;
test('pinned collection and frameless fixtures have no required resource loads',{skip:!root},()=>{
  for(const source of Object.keys(RANGE_PREFLIGHT_BLOBS)){
    const bytes=readFileSync(root+'/'+source),text=bytes.toString('utf8'),row={source,url:'/'+source};
    assert.ok(unsupportedCapability(text));
    const checked=preflightNext50Range(row,bytes,text);
    assert.equal(unsupportedCapability(checked),null);
    assert.equal(readFileSync(root+'/'+source,'utf8'),text);
    const changed=Buffer.concat([bytes,Buffer.from('<img src="unexpected.png">')]);
    assert.equal(preflightNext50Range(row,changed,changed.toString('utf8')),changed.toString('utf8'));
    assert.equal(preflightNext50Range({...row,url:row.url+'?other'},bytes,text),text);
  }
});

test('other resource-bearing sources stay blocked',()=>{
  const source='dom/nodes/other.html',text='<iframe src="child.html"></iframe>';
  const checked=preflightNext50Range({source,url:'/'+source},text,text);
  assert.equal(checked,text);assert.ok(unsupportedCapability(checked));
});
