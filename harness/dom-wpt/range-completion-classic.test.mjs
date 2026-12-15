import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { runClassicProbe } from './ranges-classic-worker.mjs';

const probe=process.env.WPT_CLASSIC_PROBE;
// Small host fault control. This is not a WPT fixture or parity evidence.
const harness=`
var resultCallbacks=[],completionCallbacks=[];
function setup(){}
function add_result_callback(fn){resultCallbacks.push(fn)}
function add_completion_callback(fn){completionCallbacks.push(fn)}
function test(fn,name){fn();for(const cb of resultCallbacks)cb({name,status:0,message:null})}
function done(){for(const cb of completionCallbacks)cb([],{status:0,message:null})}
`;
function plan(source){return {
 file:'dom/ranges/Range-set.html',resources:{},deferredTail:'staged-range-origin-v4',
 html:'<div id="log"></div>\n<script src="/resources/testharness.js"></script>\n<script src="/resources/testharnessreport.js"></script>\n<script src="../common.js"></script>\n<script></script>\n',
 scripts:[harness,'',`test(()=>{},'before');${source}`],
};}

test('native completion host control keeps an intact parser proof', {skip:!probe},()=>{
 const data=runClassicProbe(plan(''),probe);
 assert.equal(data.complete?.status,0);assert.equal(data.classicParserTail,'staged-range-origin-v4');
 assert.deepEqual(data.results.map(({name})=>name),['before']);
});

test('native completion host control rejects late origin, parser and body changes', {skip:!probe},()=>{
 const changes=[
  [`history.replaceState(null,'','?late=1')`,'fixture origin changed'],
  [`window.opener=window`,'fixture origin changed'],
  [`document.open()`,'host parser lifecycle retired'],
  [`document.body.remove()`,'host parser lifecycle body changed'],
 ];
 for(const schedule of ['add_completion_callback','setTimeout'])for(const [change,reason] of changes){
  const data=runClassicProbe(plan(`${schedule}(()=>{${change}});`),probe);
  assert.equal(data.outcome,'harness-error',`${schedule}: ${change}`);assert.equal(data.reason,reason);
  assert.deepEqual(data.results,[]);assert.equal(data.complete,null);assert.equal(data.classicHost.parserTail,undefined);
  assert.deepEqual(data.partialResults.map(({name})=>name),['before']);
 }
});


test('saved completion runs bind probe source and match frozen Chrome rows',()=>{
 const evidence=new URL('../../docs/evidence/dom-conformance-v0.8.11/range-classic-completion/',import.meta.url);
 const hash=bytes=>createHash('sha256').update(bytes).digest('hex');
 const identity=JSON.parse(readFileSync(new URL('source-identity.json',evidence)));
 for(const [file,expected] of Object.entries(identity.sourceSha256))assert.equal(hash(readFileSync(new URL('../../'+file,import.meta.url))),expected,file);
 const packed=readFileSync(new URL('five-runs.json.gz',evidence));assert.equal(hash(packed),identity.fiveRunsSha256);
 const saved=JSON.parse(gunzipSync(packed));assert.equal(saved.probeSha256,identity.probeSha256);
 const chromeBytes=gunzipSync(readFileSync(new URL('../../docs/evidence/dom-conformance-v0.8.11/rerun-wpt-9a5b1cb47/chrome-report.json.gz',import.meta.url)));
 assert.equal(hash(chromeBytes),saved.chromeReportSha256);
 const chrome=JSON.parse(chromeBytes);assert.equal(saved.reports.length,5);let count=0;
 for(const report of saved.reports){
  const expected=chrome.reports.find(row=>row.file===report.file);assert.ok(expected,report.file);
  assert.equal(report.complete.status,0);assert.equal(report.classicHost.parserTail,'staged-range-origin-v4');assert.equal(report.classicHost.origin,'http://wpt.test/'+report.file);
  assert.deepEqual(report.resources,expected.resources);assert.deepEqual(report.results.map(({name,status})=>[name,status]),expected.results.map(({name,status})=>[name,status]));
  count+=report.results.length;
 }
 assert.equal(count,33902);
});
