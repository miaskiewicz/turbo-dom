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
