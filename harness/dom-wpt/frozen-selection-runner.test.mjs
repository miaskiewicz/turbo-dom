import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {execFileSync,spawnSync} from 'node:child_process';
import {mkdtempSync,readFileSync,rmSync,writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';import {join,resolve} from 'node:path';import {fileURLToPath} from 'node:url';
import {selectedListDigest} from './common-selection.mjs';
const root=process.env.WPT_ROOT,here=fileURLToPath(new URL('.',import.meta.url)),repo=resolve(here,'../..');
const evidence=resolve(repo,'docs/evidence/dom-conformance-v0.8.11/host-certification');
test('runner rejects changed frozen lists before executing workers',{skip:!root},()=>{
 const dir=mkdtempSync(join(tmpdir(),'wpt-frozen-runner-'));
 try {
  const plan=JSON.parse(readFileSync(join(evidence,'frozen-preflight-5afb.json')));
  plan.implementation=execFileSync('git',['-C',repo,'rev-parse','HEAD'],{encoding:'utf8'}).trim();
  plan.trackedDiffSha256=createHash('sha256').update(execFileSync('git',['-C',repo,'diff','--binary','HEAD'],{maxBuffer:64*1024*1024})).digest('hex');
  const selection=join(dir,'plan.json');writeFileSync(selection,JSON.stringify(plan));
  const frozen=JSON.parse(readFileSync(join(evidence,'frozen-common-5afb.json')));
  for(const mode of ['missing','substituted']){
   const changed=structuredClone(frozen);
   if(mode==='missing')changed.variants.pop();else changed.variants[0]={...changed.variants[0],url:changed.variants[0].url+'?changed'};
   changed.count=changed.variants.length;changed.selectionSha256=selectedListDigest(changed.variants);
   const path=join(dir,mode+'.json');writeFileSync(path,JSON.stringify(changed));
   const run=spawnSync(process.execPath,[join(here,'battery-run.mjs'),'--execute','--wpt',root,'--engine','npm','--common-selection',selection,'--frozen-selection',path],{encoding:'utf8',timeout:20000});
   // A temporarily held route may reject the old preflight before the frozen
   // list check; both paths must stop before any worker executes.
   assert.notEqual(run.status,0,mode);assert.match(run.stderr,/selected WPT variants differ from frozen selection|common WPT route changed/);assert.equal(run.stdout,'');
  }
 } finally {rmSync(dir,{recursive:true,force:true});}
});
