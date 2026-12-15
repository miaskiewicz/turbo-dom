// Real browser routing mutates delivered bytes; upstream WPT files stay intact.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { spawnSync } from 'node:child_process';
import { validChromeDelivery } from './chrome-delivery.mjs';
import { checkedBatteryOutcome } from './battery-run.mjs';
const root=process.env.WPT_TEST_ROOT,chrome=process.env.WPT_CHROME,playwright=process.env.PLAYWRIGHT_CORE;
const proof=JSON.parse(readFileSync(new URL('./fixtures/chrome-delivery-control.json',import.meta.url)));
const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
test('real delivered-byte mutations fail evidence even when WPT rows still match', {skip:!root||!chrome||!playwright,timeout:60000},()=>{
  assert.equal(sha(readFileSync(chrome)),proof.chromeExecutableSha256);
  const dir=mkdtempSync(join(tmpdir(),'chrome-delivery-negative-'));
  try {
    const hook=join(dir,'hook.cjs');
    writeFileSync(hook,`const {createRequire}=require('node:module');const requireP=createRequire(${JSON.stringify(join(resolve(playwright),'package.json'))});const {chromium}=requireP('playwright-core');const launch=chromium.launch;chromium.launch=async function(...args){const browser=await Reflect.apply(launch,this,args),newPage=browser.newPage;browser.newPage=async function(...args){const page=await Reflect.apply(newPage,this,args);await page.route('**/resources/testharness.js',async route=>{const response=await route.fetch();let body=await response.body();if(process.env.DELIVERY_MUTATION==='prefix')body=Buffer.concat([Buffer.from(' '),body]);if(process.env.DELIVERY_MUTATION==='suffix')body=Buffer.concat([body,Buffer.from('\\n// foreign observer injection\\n')]);if(process.env.DELIVERY_MUTATION==='collector'){const old='add_result_callback(t => window.__wptResults.push',text=body.toString();if(text.split(old).length!==2)throw Error('collector absent');body=Buffer.from(text.replace(old,\"add_result_callback(t => (t.name === '__never__') ? null : window.__wptResults.push\"));}await route.fulfill({response,body});});return page};return browser};`);
    for (const {worker,report:control} of proof.reports.filter(row=>['chrome-worker.mjs','generated-chrome-worker.mjs'].includes(row.worker))) {
      const args=worker==='chrome-worker.mjs' ? [root,control.file,chrome,playwright,...(control.variant.includes('?')?[control.variant]:[]),JSON.stringify(control.resources)] : [root,control.file,control.variant,chrome,playwright,JSON.stringify(control.resources)];
      const run=mutation=>{
        const child=spawnSync(process.execPath,[...(mutation?['--require',hook]:[]),'harness/dom-wpt/'+worker,...args],{encoding:'utf8',timeout:15000,maxBuffer:4_000_000,env:{...process.env,DELIVERY_MUTATION:mutation}});
        assert.equal(child.status,0,child.stderr||String(child.error));return JSON.parse(child.stdout);
      };
      const baseline=run('');assert.equal(validChromeDelivery(baseline),true,worker);
      for (const mutation of ['prefix','suffix','collector']) {
        const report=run(mutation);
        assert.deepEqual(report.resources,baseline.resources,mutation);
        assert.deepEqual(report.results,baseline.results,mutation);
        assert.equal(report.complete.status,0,mutation);
        assert.equal(validChromeDelivery(report),false,mutation);
        assert.equal(checkedBatteryOutcome(report,'chrome',report.file),'harness-error',mutation);
      }
      for (const [file,hash] of Object.entries(control.resources)) assert.equal(sha(readFileSync(join(root,file))),hash,file);
    }
  } finally {rmSync(dir,{recursive:true,force:true});}
});
