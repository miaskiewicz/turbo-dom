import { test } from 'node:test';
import assert from 'node:assert/strict';
import { compareBattery } from './battery-compare.mjs';
function pair() {
  const row = {file:'dom/a.html',variant:'/dom/a.html',outcome:'complete',complete:{status:0},resources:{a:'x'},results:[{name:'a',status:0}]};
  return [{revision:'x',scope:'dom',engine:'npm',reports:[structuredClone(row)]},{revision:'x',scope:'dom',engine:'chrome',reports:[structuredClone(row)]}];
}
test('compares matching cases and excludes unsupported rows', () => {
  const [a,b]=pair(); assert.equal(compareBattery(a,b).subtests[0].outcome,'pass');
  a.reports[0].outcome='unsupported'; const result=compareBattery(a,b);
  assert.equal(result.variants[0].outcome,'excluded'); assert.equal(result.subtests.length,0);
});
test('refuses nonpassing Chrome and different resources', () => {
  let [a,b]=pair(); b.reports[0].results[0].status=1; assert.equal(compareBattery(a,b).variants[0].outcome,'uncomparable');
  [a,b]=pair(); a.reports[0].resources.a='y'; assert.equal(compareBattery(a,b).variants[0].outcome,'uncomparable');
});

test('empty or incomplete completed reports never compare', () => {
  let [a,b]=pair(); a.reports[0].results=[]; b.reports[0].results=[]; assert.equal(compareBattery(a,b).variants[0].outcome,'excluded');
  [a,b]=pair(); a.reports[0].complete.status=1; assert.equal(compareBattery(a,b).variants[0].outcome,'excluded');
});
test('virtual-clock failures remain separately attributed', () => {
  const [a,b]=pair();a.reports[0].clock='virtual';a.reports[0].results[0].status=1;
  assert.equal(compareBattery(a,b).subtests[0].outcome,'virtual-clock-needs-confirmation');
});
