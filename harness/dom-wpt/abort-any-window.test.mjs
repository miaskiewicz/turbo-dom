import test from 'node:test';
import assert from 'node:assert/strict';
import { abortPlan, SOURCE, HELPER } from './abort-any-window.mjs';
const variant=`/${SOURCE.replace(/\.js$/,'.html')}`;
test('admits only the pinned Window source and helper', {skip:!process.env.WPT_ROOT},()=>{
  const plan=abortPlan(process.env.WPT_ROOT,SOURCE,variant);
  assert.ok(plan.resources.has('/'+HELPER));
  assert.throws(()=>abortPlan(process.env.WPT_ROOT,SOURCE,variant+'?x=1'));
  assert.throws(()=>abortPlan(process.env.WPT_ROOT,'dom/abort/event.any.js','/dom/abort/event.any.html'));
});

test('rejects a changed helper before execution', {skip:!process.env.WPT_ROOT}, async ()=>{
  const { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync }=await import('node:fs');
  const { tmpdir }=await import('node:os');
  const { dirname, join }=await import('node:path');
  const root=mkdtempSync(join(tmpdir(),'wpt-abort-review-'));
  try {
    for(const file of [SOURCE,HELPER]) {mkdirSync(dirname(join(root,file)),{recursive:true});writeFileSync(join(root,file),readFileSync(join(process.env.WPT_ROOT,file)));}
    writeFileSync(join(root,HELPER),'// changed helper');
    assert.throws(()=>abortPlan(root,SOURCE,variant),/differs from reviewed/);
  } finally {rmSync(root,{recursive:true,force:true});}
});
