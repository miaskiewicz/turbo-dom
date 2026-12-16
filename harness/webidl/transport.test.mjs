import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {transportReport,verifyTransport} from './transport.mjs';
const report=JSON.parse(readFileSync(new URL('./results/final/webidl-rust-strict-final.json',import.meta.url)));
const good={status:0,signal:null,stderr:report.host.stderr};
test('original recorded Rust runs attest both modes',()=>{
 for(const mode of ['strict','chrome']){const row=JSON.parse(readFileSync(new URL(`./results/final/webidl-rust-${mode}-final.json`,import.meta.url)));assert.ok(verifyTransport({status:row.host.exit,stderr:row.host.stderr},'rust',mode).attestation.length);}
});
test('valid JSON cannot conceal exit, signal or timeout failure',()=>{
 for(const run of [{...good,status:1},{...good,status:null,signal:'SIGTERM'},{...good,error:{code:'ETIMEDOUT'}}])for(const engine of ['npm','rust']){
  const output=transportReport(report,run,engine,'strict');assert.equal(output.complete,null);assert.equal(output.transport.verified,false);assert.equal(output.observedComplete.status,0);assert.equal(output.results,report.results);
 }
});
test('wrong, missing, forged or mixed Rust mode is rejected',()=>{
 for(const stderr of ['',good.stderr.replace('"spec"','"chrome-158"'),good.stderr.replace('"accepted":true','"accepted":false'),good.stderr.replace('"browserEnv"','"npm"'),good.stderr+'turbo-dom-wpt-conformance:{"mode":"chrome-158"}\n'])assert.throws(()=>verifyTransport({...good,stderr},'rust','strict'));
 assert.throws(()=>verifyTransport({...good,stderr:'turbo-dom-wpt-conformance:{bad}\n'},'rust','strict'));
 assert.equal(transportReport(report,good,'rust','strict').complete.status,0);
});

test('CLI rejects a valid native report from a failed or wrong-mode producer',{skip:!process.env.WPT_TEST_ROOT},async()=>{
 const {mkdtempSync,writeFileSync,chmodSync,rmSync}=await import('node:fs');
 const {join}=await import('node:path');const {tmpdir}=await import('node:os');const {spawnSync}=await import('node:child_process');
 const scratch=mkdtempSync(join(tmpdir(),'idl-bad-probe-'));
 try {
  const probe=join(scratch,'probe'),output=join(scratch,'report.json');
  for(const [exit,mode]of [[3,'spec'],[0,'chrome-158']]){
   const stderr=`turbo-dom-wpt-conformance:${JSON.stringify({engine:'browserEnv',mode,control:'pi-replacement-character',accepted:mode==='spec'})}\n`;
   writeFileSync(probe,`#!/usr/bin/env node\nprocess.stderr.write(${JSON.stringify(stderr)});require('node:fs').writeSync(1,${JSON.stringify(JSON.stringify({results:report.results,complete:report.complete}))});process.exit(${exit});\n`);chmodSync(probe,0o755);
   const result=spawnSync(process.execPath,[new URL('./run.mjs',import.meta.url).pathname,'--engine=rust','--mode=strict',`--probe=${probe}`,`--wpt=${process.env.WPT_TEST_ROOT}`,`--output=${output}`],{encoding:'utf8',timeout:15000});
   assert.equal(result.status,2,result.stderr);const observed=JSON.parse(readFileSync(output,'utf8'));assert.equal(observed.complete,null);assert.equal(observed.transport.verified,false);assert.equal(observed.observedComplete.status,0);assert.equal(observed.results.length,report.results.length);
  }
 }finally{rmSync(scratch,{recursive:true,force:true});}
});
