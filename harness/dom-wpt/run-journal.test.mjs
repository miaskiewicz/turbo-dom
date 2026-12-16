import test from 'node:test';
import assert from 'node:assert/strict';
import {mkdtempSync,readFileSync,rmSync,writeFileSync,mkdirSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {createJournal,readJournal} from './run-journal.mjs';
import {addonHashes,validateBuildClaim} from './build-provenance.mjs';

test('journal retains durable partial variants without making a battery report',()=>{
 const dir=mkdtempSync(join(tmpdir(),'wpt-journal-test-'));try{
  const path=join(dir,'run.jsonl'),variants=[{source:'dom/a',url:'/a',type:'testharness'},{source:'dom/b',url:'/b',type:'testharness'}],journal=createJournal(path,{engine:'npm',variants});
  journal.record(0,{file:'dom/a',variant:'/a',outcome:'complete',results:[{name:'pass',status:0}]});
  assert.throws(()=>createJournal(path,{variants}),/EEXIST/);
  let partial=readJournal(readFileSync(path,'utf8'));assert.equal(partial.state,'partial');assert.equal(partial.records.length,1);assert.equal(partial.reports,undefined);
  const torn=readJournal(readFileSync(path,'utf8')+'{"kind":"variant"');assert.equal(torn.state,'partial');assert.equal(torn.discardedIncompleteLine,true);assert.equal(torn.records.length,1);
  journal.record(1,{file:'dom/b',variant:'/b',outcome:'timeout',results:[]});journal.finish({complete:1,timeout:1});
  const complete=readJournal(readFileSync(path,'utf8'));assert.equal(complete.state,'recorded');assert.equal(complete.records.length,2);assert.equal(complete.footer.totals.timeout,1);
  assert.throws(()=>readJournal(readFileSync(path,'utf8')+'{"kind":"complete"}\n'),/data after/);
 } finally {rmSync(dir,{recursive:true,force:true});}
});
test('journal rejects wrong order and incomplete footer',()=>{
 const header=JSON.stringify({kind:'header',version:1,variants:[{source:'a',url:'/a'}]})+'\n';
 assert.throws(()=>readJournal(header+JSON.stringify({kind:'variant',index:0,report:{file:'wrong',variant:'/a'}})+'\n'),/invalid journal variant/);
 assert.throws(()=>readJournal(header+JSON.stringify({kind:'complete',totals:{}})+'\n'),/premature/);
});
test('addon hashing includes CSS, Promise and collection addons; claim is source-specific',()=>{
 const dir=mkdtempSync(join(tmpdir(),'wpt-addon-test-'));try{
  mkdirSync(join(dir,'native-css'));mkdirSync(join(dir,'native-promise'));mkdirSync(join(dir,'native-collections'));writeFileSync(join(dir,'native-promise','promise.node'),'native-promise');writeFileSync(join(dir,'native-collections','collections.node'),'native-collections');writeFileSync(join(dir,'parser.node'),'parser');writeFileSync(join(dir,'native-css','css.node'),'css');
  const addons=addonHashes(dir);assert.deepEqual(addons.map(x=>x.name),['parser.node','native-css/css.node','native-promise/promise.node','native-collections/collections.node']);assert.notEqual(addons[0].sha256,addons[1].sha256);writeFileSync(join(dir,'native-promise','promise.node'),'changed Promise payload');assert.notEqual(addonHashes(dir)[2].sha256,addons[2].sha256);
  const claim={sourceCommit:'abc',trackedDiffSha256:'d'.repeat(64),commands:{parser:'build parser',css:'build css',native:'build native'}};
  assert.match(validateBuildClaim(claim,'abc',claim.trackedDiffSha256).kind,/caller-supplied/);
  const payloads=validateBuildClaim({...claim,commands:{...claim.commands,promise:'build Promise',collection:'build collection'}},'abc',claim.trackedDiffSha256);assert.equal(payloads.commands.promise,'build Promise');assert.equal(payloads.commands.collection,'build collection');assert.throws(()=>validateBuildClaim({...claim,commands:{...claim.commands,promise:''}},'abc',claim.trackedDiffSha256),/nonempty/);
  assert.throws(()=>validateBuildClaim({...claim,sourceCommit:'wrong'},'abc',claim.trackedDiffSha256));assert.throws(()=>validateBuildClaim({...claim,commands:{...claim.commands,css:''}},'abc',claim.trackedDiffSha256));assert.throws(()=>validateBuildClaim(claim,'abc','e'.repeat(64)));
 } finally {rmSync(dir,{recursive:true,force:true});}
});

test('journal write failure propagates without recording a fake worker error',async()=>{
 const {recordReport}=await import('./battery-run.mjs');const rows=[],error=Error('disk full');let calls=0;
 assert.throws(()=>recordReport(rows,{record(){calls++;throw error}},{file:'dom/a',variant:'/a',outcome:'complete'}),/disk full/);
 assert.equal(calls,1);assert.deepEqual(rows,[]);
});
