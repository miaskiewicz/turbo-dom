import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {execFileSync,spawnSync} from 'node:child_process';
import {existsSync,mkdtempSync,rmSync,writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';import {join,resolve} from 'node:path';import {fileURLToPath} from 'node:url';
import {selectedListDigest,validateFrozenSelection} from './common-selection.mjs';
import {commonSelection,plan,readCohorts} from './battery-plan.mjs';
import {dispatch} from './dispatch.mjs';
import {loadOfficialManifest,WPT_REVISION} from './official-manifest.mjs';
import {NODE_DOCUMENT_CASES} from './nodes-document-worker.mjs';
const root=process.env.WPT_ROOT,here=fileURLToPath(new URL('.',import.meta.url)),repo=resolve(here,'../..');
test('runner rejects changed frozen lists before executing workers',{skip:!root},async()=>{
 const dir=mkdtempSync(join(tmpdir(),'wpt-frozen-runner-'));
 try {
  const files=loadOfficialManifest(join(here,'official-dom-manifest.json'),root);
  const rows=plan(files,await readCohorts(join(here,'cohorts')));
  const tools={chrome:'configured',playwright:'configured',probe:'configured',documentProbe:'configured',asyncProbe:'configured',classicProbe:'configured'};
  const common=commonSelection(rows,(row,engine)=>{
   const route=dispatch(row,engine,tools,NODE_DOCUMENT_CASES);
   return route && existsSync(join(here,route.script)) ? route : null;
  });
  const variants=common.map(({source,url})=>({source,url}));
  const frozen={wptRevision:WPT_REVISION,variants,count:variants.length,selectionSha256:selectedListDigest(variants)};
  assert.equal(validateFrozenSelection(frozen,variants,WPT_REVISION),frozen.selectionSha256);
  const preflight={kind:'WPT execution plan; no tests executed',preflight:true,revision:WPT_REVISION,
   implementation:execFileSync('git',['-C',repo,'rev-parse','HEAD'],{encoding:'utf8'}).trim(),
   trackedDiffSha256:createHash('sha256').update(execFileSync('git',['-C',repo,'diff','--binary','HEAD'],{maxBuffer:64*1024*1024})).digest('hex'),
   commonVariants:common.map(row=>({...row,preflight:{npm:'ready',browserEnv:'ready',chrome:'ready'}}))};
  const selection=join(dir,'plan.json');writeFileSync(selection,JSON.stringify(preflight));
  for(const mode of ['missing','substituted']){
   const changed=structuredClone(frozen);
   if(mode==='missing')changed.variants.pop();else changed.variants[0]={...changed.variants[0],url:changed.variants[0].url+'?changed'};
   changed.count=changed.variants.length;changed.selectionSha256=selectedListDigest(changed.variants);
   const path=join(dir,mode+'.json');writeFileSync(path,JSON.stringify(changed));
   const run=spawnSync(process.execPath,[join(here,'battery-run.mjs'),'--execute','--wpt',root,'--engine','npm','--common-selection',selection,'--frozen-selection',path],{encoding:'utf8',timeout:20000});
   assert.notEqual(run.status,0,mode);assert.match(run.stderr,/selected WPT variants differ from frozen selection/);assert.equal(run.stdout,'');
  }
 } finally {rmSync(dir,{recursive:true,force:true});}
});
