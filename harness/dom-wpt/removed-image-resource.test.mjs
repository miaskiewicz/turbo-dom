import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,mkdtempSync,mkdirSync,writeFileSync,rmSync,symlinkSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {execFileSync} from 'node:child_process';
import {validChromeDelivery} from './chrome-delivery.mjs';
import {reviewMissingImageResource,validMissingImageManifest} from './removed-image-resource.mjs';
const proof=JSON.parse(readFileSync(new URL('./fixtures/chrome-delivery-control.json',import.meta.url)));
const fixture=()=>structuredClone(proof.reports.find(row=>row.report.file.endsWith('ParentNode-querySelectorAll-removed-elements.html')).report);
test('real removed-image control records an exact failing image GET',()=>{
  const row=fixture(),delivery=row.chromeDelivery;
  assert.equal(validChromeDelivery(row),true);
  assert.equal(delivery.errors.length,0);
  const missing=delivery.responses.filter(row=>row.kind==='expected-missing');
  assert.equal(missing.length,1);assert.equal(missing[0].status,404);
  assert.equal(missing[0].bytes,20);assert.equal(missing[0].requestMethod,'GET');
  assert.equal(Object.hasOwn(row.resources,'dom/nodes/foo.jpg'),false);
  assert.equal(delivery.ignored.some(row=>row.path.includes('foo.jpg')),false);
});
test('missing-image exception rejects foreign requests and altered receipts',()=>{
  const mutations=[
    row=>{delete row.chromeDelivery.resourceManifest;},
    row=>{delete row.chromeDelivery.resourceManifestChecks;},
    row=>{row.chromeDelivery.resourceManifestChecks.after=null;},
    row=>{row.chromeDelivery.resourceManifest.missing.absence.treeEntry='present';},
    row=>{row.resources['extra.js']='0'.repeat(64);},
    row=>{row.variant+='?x';},
    ...['status','requestMethod','resourceType','frameScope','referrer','path','sha256','bytes','resource'].map(key=>row=>{
      const response=row.chromeDelivery.responses.find(r=>r.kind==='expected-missing');
      response[key]=({status:200,requestMethod:'HEAD',resourceType:'Fetch',frameScope:'other',referrer:'http://foreign.test/',path:'/dom/nodes/other.jpg',sha256:'0'.repeat(64),bytes:21,resource:'dom/nodes/foo.jpg'})[key];
    }),
    row=>{const response=row.chromeDelivery.responses.find(r=>r.kind==='expected-missing');response.url+='?x';},
    row=>{const response=structuredClone(row.chromeDelivery.responses.find(r=>r.kind==='expected-missing'));response.captureId+='duplicate';row.chromeDelivery.responses.push(response);},
  ];
  for(const mutate of mutations){const row=fixture();mutate(row);assert.equal(validChromeDelivery(row),false);}
  const row=fixture();row.chromeDelivery.responses=row.chromeDelivery.responses.filter(r=>r.kind!=='expected-missing');
  assert.equal(validChromeDelivery(row),true,'browser may cancel the short-lived image request');
  assert.equal(validMissingImageManifest(row,null),false);
  delete row.chromeDelivery.resourceManifest;delete row.chromeDelivery.resourceManifestChecks;
  assert.equal(validChromeDelivery(row),false,'manifest is required even if request was canceled');
});
test('admission checks pinned tree absence and actual working tree absence',{skip:!process.env.WPT_ROOT},()=>{
  const row=fixture(),root=process.env.WPT_ROOT;
  assert.deepEqual(reviewMissingImageResource(root,row.file,row.variant,row.resources),row.chromeDelivery.resourceManifest);
  assert.equal(reviewMissingImageResource(root,'other.html','/other.html',{}),null);
  assert.throws(()=>reviewMissingImageResource(root,row.file,row.variant,{...row.resources,'extra.js':'0'.repeat(64)}),/closure/);
  const dir=mkdtempSync(join(tmpdir(),'wpt-missing-resource-'));
  try{
    execFileSync('git',['init','--quiet',dir]);
    const objects=execFileSync('git',['rev-parse','--path-format=absolute','--git-path','objects'],{cwd:root,encoding:'utf8'}).trim();
    writeFileSync(join(dir,'.git/objects/info/alternates'),objects+'\n');
    mkdirSync(join(dir,'dom/nodes'),{recursive:true});
    assert.ok(reviewMissingImageResource(dir,row.file,row.variant,row.resources));
    const path=join(dir,'dom/nodes/foo.jpg');writeFileSync(path,'present');
    assert.throws(()=>reviewMissingImageResource(dir,row.file,row.variant,row.resources),/exists/);
    rmSync(path);symlinkSync('absent-target',path);
    assert.throws(()=>reviewMissingImageResource(dir,row.file,row.variant,row.resources),/exists/);
  }finally{rmSync(dir,{recursive:true,force:true});}
});
test('real extra missing-resource fetches remain closure errors',{skip:!process.env.WPT_TEST_ROOT||!process.env.WPT_CHROME||!process.env.PLAYWRIGHT_CORE,timeout:20000},()=>{
  const row=fixture(),dir=mkdtempSync(join(tmpdir(),'wpt-missing-request-'));
  try{
    const hook=join(dir,'hook.cjs');
    writeFileSync(hook,`const {createRequire}=require('node:module');const requireP=createRequire(${JSON.stringify(join(process.env.PLAYWRIGHT_CORE,'package.json'))});const {chromium}=requireP('playwright-core');const launch=chromium.launch;chromium.launch=async function(...args){const browser=await Reflect.apply(launch,this,args),newPage=browser.newPage;browser.newPage=async function(...args){const page=await Reflect.apply(newPage,this,args),goto=page.goto;page.goto=async function(...args){const result=await Reflect.apply(goto,this,args);await page.evaluate(async path=>{await fetch(path)},process.env.EXTRA_MISSING_PATH);return result};return page};return browser};`);
    for(const path of ['/dom/nodes/other.jpg','/dom/nodes/foo.jpg']){
      const output=execFileSync(process.execPath,['--require',hook,'harness/dom-wpt/chrome-worker.mjs',process.env.WPT_TEST_ROOT,row.file,process.env.WPT_CHROME,process.env.PLAYWRIGHT_CORE,JSON.stringify(row.resources)],{encoding:'utf8',timeout:15000,env:{...process.env,EXTRA_MISSING_PATH:path}});
      const report=JSON.parse(output);assert.deepEqual(report.results,row.results);assert.equal(report.complete.status,0);
      assert.equal(validChromeDelivery(report),false,path);assert.ok(report.chromeDelivery.errors.length,path);
    }
  }finally{rmSync(dir,{recursive:true,force:true});}
});
