// Real transport mechanism controls, not additional WPT variants.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { createServer } from 'node:http';
import { createRequire } from 'node:module';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { CHROME_INIT, createChromeDelivery, instrumentChromeResource, validChromeDelivery } from './chrome-delivery.mjs';
const root=process.env.WPT_TEST_ROOT,chrome=process.env.WPT_CHROME,playwright=process.env.PLAYWRIGHT_CORE;
const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
test('raw browser bytes preserve UTF-8 and legacy decoding, including worker responses', {skip:!root||!chrome||!playwright,timeout:30000},async()=>{
  assert.equal(sha(readFileSync(chrome)),'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');
  const require=createRequire(resolve(playwright,'package.json')),{chromium}=require('playwright-core');
  const helper=readFileSync(resolve(root,'resources/testharness.js'));
  assert.equal(sha(helper),'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa');
  const script=Buffer.concat([Buffer.from('globalThis.__codec="é∑→"; // raw UTF8 and invalid UTF8: '),Buffer.from([0x81]),Buffer.from('\n')]);
  const resources=new Map([['/resources/testharness.js',helper],['/probe.js',script],['/worker.js',Buffer.from("importScripts('/probe.js');postMessage(__codec);")]]);
  for(const [name,meta]of [['classic',''],['utf8','<meta charset=utf-8>']])resources.set('/'+name+'.html',Buffer.from(`<!doctype html>${meta}<script src="/resources/testharness.js"></script><script src="/probe.js"></script><script>new Worker('/worker.js').onmessage=e=>window.__workerCodec=e.data;</script>`));
  const server=createServer((request,response)=>{
    const path=new URL(request.url,'http://fixture.invalid').pathname,body=resources.get(path);
    if(!body){response.statusCode=404;response.end('missing WPT resource');return;}
    response.setHeader('content-type',path.endsWith('.js')?'text/javascript':'text/html');
    response.end(instrumentChromeResource(path,body));
  });
  await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
  const origin='http://127.0.0.1:'+server.address().port;
  const browser=await chromium.launch({executablePath:chrome,headless:true});
  try {
    for(const mode of ['classic','utf8']) {
      let baseline;
      for(const observed of [false,true]) {
        const page=await browser.newPage(),readbacks=[];
        page.on('response',response=>{if(response.url().endsWith('/resources/testharness.js'))readbacks.push(response.body().then(sha));});
        const source=mode+'.html',frozen=new Map([...resources].filter(([path])=>!path.endsWith('.html')||path==='/'+source));
        const delivery=observed?createChromeDelivery(frozen,new Map(),'chrome-worker.mjs'):null;
        if(delivery)await delivery.observe(page,origin);else await page.addInitScript({content:CHROME_INIT});
        await page.goto(origin+'/'+source,{waitUntil:'load'});
        await page.waitForFunction(()=>window.__workerCodec);
        const state=await page.evaluate(()=>({charset:document.characterSet,value:window.__codec,workerValue:window.__workerCodec}));
        const decoded=(await Promise.all(readbacks))[0];
        if(!observed)baseline=state;
        else {
          assert.deepEqual(state,baseline);
          assert.equal(state.charset,mode==='classic'?'windows-1252':'UTF-8');
          assert.equal(state.workerValue,'é∑→');
          assert.equal(state.value,mode==='classic'?'Ã©âˆ‘â†’':'é∑→');
          const report={file:source,variant:'/'+source,resources:Object.fromEntries([...frozen].map(([path,body])=>[path.slice(1),sha(body)])),chromeDelivery:await delivery.finish()};
          assert.equal(validChromeDelivery(report),true);
          const helperBody=report.chromeDelivery.responses.find(row=>row.resource==='resources/testharness.js');
          assert.equal(helperBody.sha256,sha(instrumentChromeResource('/resources/testharness.js',helper)));
          assert.equal(helperBody.contentType,'text/javascript');
          if(mode==='classic')assert.notEqual(decoded,helperBody.sha256);else assert.equal(decoded,helperBody.sha256);
          assert.equal(report.chromeDelivery.responses.filter(row=>row.resource==='probe.js').length,2);
          assert.ok(report.chromeDelivery.responses.filter(row=>row.resource==='probe.js').every(row=>row.sha256===sha(script)));
        }
        await page.close();
      }
    }
  } finally {await browser.close();await new Promise(resolve=>server.close(resolve));}
});
