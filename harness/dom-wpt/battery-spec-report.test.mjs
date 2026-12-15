import {test} from 'node:test';
import assert from 'node:assert/strict';
import {specBatteryReport} from './battery-spec-report.mjs';
import {compareBattery} from './battery-compare.mjs';
function battery() {
  return {kind:'WPT variant battery',revision:'pinned',scope:'dom',engine:'npm',domConformance:'spec',reports:[{file:'dom/a.html',variant:'/dom/a.html',outcome:'complete',domConformance:'spec',complete:{status:0},resources:{'dom/a.html':'hash'},execution:{traceTruncated:false,trace:[{stage:'dom-conformance',engine:'npm',mode:'spec',control:'pi-replacement-character',accepted:true}]},results:[{name:'original passing assertion',status:0},{name:'original failing assertion',status:1,message:'WPT assertion failed'}]}]};
}
test('spec score uses every original complete assertion without a Chrome oracle',()=>{
  const result=specBatteryReport(battery());
  assert.equal(result.counts.pass,1);assert.equal(result.counts.fail,1);
  assert.deepEqual(result.subtests.map(row=>row.outcome),['pass','fail']);
  assert.equal(result.subtests[1].message,'WPT assertion failed');
  assert.match(result.oracle,/no Chrome filtering or deviation suppression/);
});
test('spec score rejects compatibility, missing-mode, and duplicate rows',()=>{
  for(const mode of [undefined,'chrome-158']) {const data=battery();data.domConformance=mode;assert.throws(()=>specBatteryReport(data),/explicit spec/);}
  const duplicate=battery();duplicate.reports.push(duplicate.reports[0]);assert.throws(()=>specBatteryReport(duplicate),/duplicate/);
  const names=battery();names.reports[0].results.push(names.reports[0].results[0]);assert.throws(()=>specBatteryReport(names),/duplicate/);
  assert.throws(()=>compareBattery(battery(),{}),/Chrome comparison requires/);
});
test('spec score retains but does not count incomplete or unattested observations',()=>{
  for(const mutate of [r=>r.execution.trace=[],r=>r.execution.trace[0].mode='chrome-158',r=>r.domConformance='chrome-158',r=>r.complete.status=1,r=>r.outcome='unsupported']) {
    const data=battery();mutate(data.reports[0]);const result=specBatteryReport(data);
    assert.equal(result.counts.pass,0);assert.equal(result.counts.fail,0);
    assert.ok(result.subtests.length>=2);assert.ok(result.subtests.every(row=>!row.counted));
  }
});

test('spec report rejects missing or changed frozen selection entries',()=>{
  for (const selection of [{variants:2,sha256:'a'.repeat(64),planSha256:'b'.repeat(64)},{variants:1,sha256:'a'.repeat(64),planSha256:'b'.repeat(64)}]) {
    const data=battery();data.selection=selection;assert.throws(()=>specBatteryReport(data),/selection mismatch/);
  }
});

test('spec score counts all WPT statuses from attested incomplete variants',()=>{
  const data=battery();
  data.reports[0].results.push(...[2,3,4].map(status=>({name:'WPT status '+status,status})));
  const result=specBatteryReport(data);
  assert.equal(result.counts.incomplete,1);
  for(const key of ['pass','fail','timeout','notRun','preconditionFailed']) assert.equal(result.counts[key],1,key);
  assert.equal(result.counts.subtests,5);assert.equal(result.counts.unscoredSubtests,0);
  assert.ok(result.subtests.every(row=>row.counted));
});
test('raw failures remain counted as observations when adapter evidence is invalid',()=>{
  const data=battery();data.reports[0].execution.traceTruncated=true;
  data.reports[0].results.push(...[2,3,4].map(status=>({name:'raw WPT status '+status,status})));
  const result=specBatteryReport(data);
  assert.equal(result.counts.harnessError,1);assert.equal(result.counts.subtests,0);assert.equal(result.counts.unscoredSubtests,5);
  for(const key of ['pass','fail','timeout','notRun','preconditionFailed']) assert.equal(result.observedCounts[key],1,key);
});

test('Chrome comparator rejects removing the spec header while row mode proof remains',()=>{
  const data=battery();delete data.domConformance;
  assert.throws(()=>compareBattery(data,{}),/legacy downgrade forbidden/);
  delete data.reports[0].domConformance;
  assert.throws(()=>compareBattery(data,{}),/legacy downgrade forbidden/);
});
