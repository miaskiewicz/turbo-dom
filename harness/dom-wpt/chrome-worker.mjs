import { SOURCE as OPAQUE_HELPER_SOURCE, HELPER as OPAQUE_HELPER, isReviewedHelper } from './cohorts/opaque-unsupported-helper.mjs';
import { snapshotResources } from './resource-snapshot.mjs';
import { createServer } from 'node:http';
import { extname, resolve } from 'node:path';
import { createRequire } from 'node:module';

const [root, file, executable, playwrightPath, expectedJson] = process.argv.slice(2);
let snapshot;
try { snapshot=snapshotResources(root,file,JSON.parse(expectedJson)); }
catch(error) {
  await new Promise(resolve=>process.stdout.write(JSON.stringify({file,outcome:'harness-error',reason:`resource snapshot: ${error.message}`,resourceMismatch:true,observedResources:error.observedResources ?? {},resources:error.observedResources ?? {},results:[],complete:null}),resolve));
  process.exit(0);
}
const {frozen,observed}=snapshot;
if (file === OPAQUE_HELPER_SOURCE && !isReviewedHelper(file, frozen.get('/'+file).toString('utf8'), OPAQUE_HELPER, frozen.get('/'+OPAQUE_HELPER).toString('utf8'))) throw new Error('unreviewed fixture or helper bytes');
const require = createRequire(resolve(playwrightPath, 'package.json'));
const { chromium } = require('playwright-core');
const server = createServer((request, response) => {
  try {
    const url=new URL(request.url,'http://wpt.invalid');
    if(url.search || url.hash) throw Error('query resource unavailable');
    const path=decodeURIComponent(url.pathname);
    let body=frozen.get(path);
    if(!body) throw Error('resource was not declared');
    if(path==='/resources/testharness.js') body=Buffer.concat([body, Buffer.from(`\nadd_result_callback(t => window.__wptResults.push({name:t.name,status:t.status,message:t.message}));\nadd_completion_callback((_,s) => window.__wptComplete={status:s.status,message:s.message});\n`)]);
    response.setHeader('content-type', extname(path)==='.js' ? 'text/javascript' : 'text/html');
    response.end(body);
  } catch { response.statusCode=404; response.end('missing WPT resource'); }
});
await new Promise(r=>server.listen(0,'127.0.0.1',r));
let browser;
try {
  browser=await chromium.launch({executablePath:executable,headless:true});
  const page=await browser.newPage();
  await page.addInitScript(()=>{window.__wptResults=[];window.__wptComplete=null});
  await page.goto(`http://127.0.0.1:${server.address().port}/${file}`,{waitUntil:'load'});
  await page.waitForFunction(()=>window.__wptComplete!==null,null,{timeout:10000});
  const data=await page.evaluate(()=>({results:window.__wptResults,complete:window.__wptComplete}));
  process.stdout.write(JSON.stringify({file,browserVersion:browser.version(),resources:observed,...data}));
} finally { if(browser) await browser.close(); server.close(); }
