import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
const require=createRequire(import.meta.url), {chromium}=require(process.env.PLAYWRIGHT_CORE);
const sourcePath='harness/dom-wpt/virtual-event-loop-control.js';
const source=readFileSync(sourcePath,'utf8'), harness=readFileSync(process.env.WPT_CHECKOUT+'/resources/testharness.js','utf8');
const binary='/private/tmp/turbo-dom-chrome-158/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing';
const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
const browser=await chromium.launch({executablePath:binary,headless:true});
try {
 const page=await browser.newPage();
 const escape=script=>script.replaceAll('</script','<\\/script');
 const setupScript=`globalThis.__clockRows=[];setup({explicit_done:true,output:false});add_result_callback(t=>__clockRows.push({name:t.name,status:t.status,message:t.message}));add_completion_callback((_,s)=>globalThis.__clockComplete={status:s.status,message:s.message});`;
 await page.setContent(`<!doctype html><script>${escape(harness)}</script><script>${escape(setupScript)}\n${escape(source)}\ndone();</script>`);
 await page.waitForFunction(()=>globalThis.__clockComplete!==undefined,{timeout:5000});
 const result=await page.evaluate(()=>({rows:globalThis.__clockRows,complete:globalThis.__clockComplete,trace:globalThis.__clockTrace}));
 writeFileSync('harness/dom-wpt/oracles/virtual-event-loop-chrome-158.json',JSON.stringify({version:browser.version(),chromeSha256:sha(readFileSync(binary)),sourceSha256:sha(source),harnessSha256:sha(harness),collectorSha256:sha(readFileSync(import.meta.filename)),result},null,2)+'\n');
} finally {await browser.close()}
