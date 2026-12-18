import {nativeAssertionData} from './native-assertion-delivery.mjs';
import { createChromeDelivery, instrumentChromeResource } from './chrome-delivery.mjs';
// Exact WPT source plus exact helper. The helper has one 5ms AbortSignal
// timeout test; no fetch, frame, parser-time, cross-realm or worker behavior.
import { createHash } from 'node:crypto';
import { createServer } from 'node:http';
import { mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { join, resolve, sep } from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { makeAsyncProbe } from './browser-env-async.mjs';
import { generatedWindow, gitBlobHash, UnsupportedGeneratedTest } from './generated-window.mjs';

export const SOURCE='dom/abort/abort-signal-any.any.js';
export const HELPER='dom/abort/resources/abort-signal-any-tests.js';
export const BLOBS=Object.freeze({[SOURCE]:'b4abb14c1a3eff64cee0c171c1ca03cf89ccc9af',[HELPER]:'8f897c934e87eab427004268299c1c547a957727'});
export function abortPlan(rootArg,file,variant) {
  if(file!==SOURCE||variant!==`/${SOURCE.replace(/\.js$/,'.html')}`)throw new UnsupportedGeneratedTest('unreviewed abort Window variant');
  const root=realpathSync(rootArg), frozen=new Map();
  function read(path) {
    if(frozen.has(path))return frozen.get(path);
    const target=realpathSync(resolve(root,`.${path}`));
    if(!target.startsWith(root+sep))throw new Error('resource outside WPT root');
    const bytes=readFileSync(target);frozen.set(path,bytes);return bytes;
  }
  const source=read('/'+SOURCE).toString('utf8');
  if(gitBlobHash(source)!==BLOBS[SOURCE]||gitBlobHash(read('/'+HELPER).toString('utf8'))!==BLOBS[HELPER])throw new UnsupportedGeneratedTest('abort source or helper differs from reviewed WPT blob');
  const entry=generatedWindow(file,variant,source,{[SOURCE]:BLOBS[SOURCE]});
  const expected=['/resources/testharness.js','/resources/testharnessreport.js','/'+HELPER,'/'+SOURCE];
  if(JSON.stringify(entry.resources)!==JSON.stringify(expected))throw new UnsupportedGeneratedTest('unexpected abort helper closure');
  const resources=new Map(expected.map(path=>[path,read(path)]));
  const hashes=Object.fromEntries([...resources].map(([path,bytes])=>[path.slice(1),createHash('sha256').update(bytes).digest('hex')]));
  return {file,variant,entry,resources,hashes};
}
export function runBrowserEnv(plan,executable) {
  const scripts=[plan.resources.get('/resources/testharness.js').toString('utf8'),plan.resources.get('/'+HELPER).toString('utf8'),plan.resources.get('/'+SOURCE).toString('utf8')];
  const dir=mkdtempSync(join(tmpdir(),'wpt-abort-any-'));
  try {
    const path=join(dir,'probe.js');writeFileSync(path,makeAsyncProbe(scripts));
    const run=spawnSync(executable,[path],{encoding:'utf8',timeout:12000,maxBuffer:8*1024*1024});
    if(run.error||run.status!==0)throw new Error(run.error?.message||run.stderr||`exit ${run.status}`);
    return {file:plan.file,variant:plan.variant,host:run.stderr.trim(),clock:'virtual',resources:plan.hashes,...nativeAssertionData(JSON.parse(run.stdout))};
  } finally {rmSync(dir,{recursive:true,force:true});}
}
export async function runChrome(plan,executable,playwrightPath) {
  const require=createRequire(resolve(playwrightPath,'package.json')),{chromium}=require('playwright-core');
  const delivery=createChromeDelivery(plan.resources,new Map([[plan.variant,plan.entry.html]]),'abort-any-window.mjs');
  const server=createServer((request,response)=>{
    try {
      const url=new URL(request.url,'http://wpt.invalid');
      if(url.search||url.hash)throw new Error('unexpected query');
      if(url.pathname===plan.variant){response.setHeader('content-type','text/html; charset=utf-8');response.end(plan.entry.html);return;}
      let body=plan.resources.get(decodeURIComponent(url.pathname));if(!body)throw new Error('undeclared resource');
      body=instrumentChromeResource(decodeURIComponent(url.pathname),body);
      response.setHeader('content-type','text/javascript; charset=utf-8');response.end(body);
    } catch {response.statusCode=404;response.end('missing WPT resource');}
  });
  await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));let browser;
  try {
    browser=await chromium.launch({executablePath:executable,headless:true});const page=await browser.newPage();
    await delivery.observe(page,`http://127.0.0.1:${server.address().port}`);
    await page.goto(`http://127.0.0.1:${server.address().port}${plan.variant}`,{waitUntil:'load'});
    await page.waitForFunction(()=>window.__wptComplete!==null,null,{timeout:10000});
    const data=await page.evaluate(()=>({results:window.__wptResults,complete:window.__wptComplete}));
    return {file:plan.file,variant:plan.variant,resources:plan.hashes,browserVersion:browser.version(),chromeDelivery:await delivery.finish(),...data};
  } finally {if(browser)await browser.close();server.close();}
}
async function main(){
  const [root,engine,file,variant,executable,playwright]=process.argv.slice(2);
  if(!['browserEnv','chrome'].includes(engine)||!root||!file||!variant||!executable||(engine==='chrome'&&!playwright))throw new Error('usage: abort-any-window.mjs WPT_ROOT ENGINE SOURCE VARIANT EXECUTABLE [PLAYWRIGHT]');
  try {const plan=abortPlan(root,file,variant);process.stdout.write(JSON.stringify(engine==='chrome'?await runChrome(plan,executable,playwright):runBrowserEnv(plan,executable)));}
  catch(error){if(!(error instanceof UnsupportedGeneratedTest))throw error;process.stdout.write(JSON.stringify({file,variant,outcome:'unsupported',reason:error.message,results:[],complete:null}));}
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url))await main();
