import { test } from 'node:test';
import assert from 'node:assert/strict';
import { ACTIVE_SOURCE, ACTIVE_SHA256, validActiveSource } from './active-default.mjs';
import { expectsClassicHost, validClassicEvidence } from './range-classic.mjs';
import { prepareBatteryReport, summarizeBatteryReports } from '../battery-run.mjs';
import { dispatch } from '../dispatch.mjs';
import { NODE_DOCUMENT_CASES } from '../nodes-document-worker.mjs';
import { plan, readCohorts } from '../battery-plan.mjs';
import { loadOfficialManifest } from '../official-manifest.mjs';
import { preflightResource } from '../battery-run.mjs';

test('inactive source and host evidence fail closed while retaining results',()=>{
 assert.equal(validActiveSource(ACTIVE_SOURCE,{[ACTIVE_SOURCE]:ACTIVE_SHA256}),true);
 assert.equal(validActiveSource(ACTIVE_SOURCE,{[ACTIVE_SOURCE]:'changed'}),false);
 assert.equal(expectsClassicHost('browserEnv',ACTIVE_SOURCE),true);
 const host={model:'preparsed-document-output-suppressed',focusHost:'not-probed',inputHost:'no-activation'};
 assert.equal(validClassicEvidence(host,ACTIVE_SOURCE,'browserEnv'),true);
 for(const field of ['focusHost','inputHost']) {const missing={...host};delete missing[field];assert.equal(validClassicEvidence(missing,ACTIVE_SOURCE,'browserEnv'),false);assert.equal(validClassicEvidence({...host,[field]:'wrong'},ACTIVE_SOURCE,'browserEnv'),false)}
 const row={source:ACTIVE_SOURCE,url:'/'+ACTIVE_SOURCE,type:'testharness'},results=[{name:'pass',status:0},{name:'fail',status:1}];
 const result={file:ACTIVE_SOURCE,results,complete:{status:0},classicHost:host};
 const report=prepareBatteryReport(result,'browserEnv',row,{}),totals=summarizeBatteryReports([row],[report],'browserEnv');
 assert.equal(totals.pass,0);assert.equal(totals.fail,0);assert.equal(totals.classicHostPass,1);assert.equal(totals.classicHostFail,1);
 const invalid=prepareBatteryReport({...result,classicHost:{model:host.model}},'browserEnv',row,{});assert.equal(invalid.outcome,'harness-error');assert.deepEqual(invalid.results,results);
});
test('inactive fixture has a reviewed shared plan and exact native route',{skip:!process.env.WPT_ROOT},async()=>{
 const root=process.env.WPT_ROOT,files=loadOfficialManifest(new URL('../official-dom-manifest.json',import.meta.url).pathname,root);
 const rows=plan(files,await readCohorts(new URL('.',import.meta.url).pathname));
 const row=rows.find(x=>x.source===ACTIVE_SOURCE&&x.url==='/'+ACTIVE_SOURCE);assert.ok(row);
 const tracked=new Set(files.map(x=>x.path));
 for(const engine of ['npm','browserEnv','chrome']){assert.equal(row.support[engine],'reviewed');assert.ok(dispatch(row,engine,{chrome:'c',playwright:'p',documentProbe:'d'},NODE_DOCUMENT_CASES));assert.equal(preflightResource(root,row,engine,tracked).status,'ready')}
 assert.equal(dispatch({...row,url:row.url+'?x=1'},'browserEnv',{documentProbe:'d'},NODE_DOCUMENT_CASES),null);
});
