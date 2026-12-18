import { reviewMissingImageResource } from './removed-image-resource.mjs';
import { createChromeDelivery, instrumentChromeResource } from './chrome-delivery.mjs';
import { SOURCE as SHADOW_QUERY_SOURCE, BLOB as SHADOW_QUERY_BLOB, isShadowQuery, allowedShadowRequest } from './range-shadow-query.mjs';
import { gitBlobHash } from './generated-window.mjs';
import { SOURCE as OPAQUE_HELPER_SOURCE, HELPER as OPAQUE_HELPER, isReviewedHelper } from './cohorts/opaque-unsupported-helper.mjs';
import { snapshotResources } from './resource-snapshot.mjs';
import { createServer } from 'node:http';
import { extname, resolve } from 'node:path';
import { createRequire } from 'node:module';

const [root, file, executable, playwrightPath, fifthArg, sixthArg] = process.argv.slice(2);
const variant = sixthArg ? fifthArg : null, expectedJson = sixthArg ?? fifthArg;
if ((file === SHADOW_QUERY_SOURCE || variant !== null) && !isShadowQuery(file, variant)) throw new Error('unreviewed shadow query variant');
let snapshot;
try { snapshot=snapshotResources(root,file,JSON.parse(expectedJson)); }
catch(error) {
  await new Promise(resolve=>process.stdout.write(JSON.stringify({file,outcome:'harness-error',reason:`resource snapshot: ${error.message}`,resourceMismatch:true,observedResources:error.observedResources ?? {},resources:error.observedResources ?? {},results:[],complete:null}),resolve));
  process.exit(0);
}
const {frozen,observed}=snapshot;
if (file === SHADOW_QUERY_SOURCE && gitBlobHash(frozen.get('/'+file).toString('utf8')) !== SHADOW_QUERY_BLOB) throw new Error('unreviewed shadow query source');
if (file === OPAQUE_HELPER_SOURCE && !isReviewedHelper(file, frozen.get('/'+file).toString('utf8'), OPAQUE_HELPER, frozen.get('/'+OPAQUE_HELPER).toString('utf8'))) throw new Error('unreviewed fixture or helper bytes');
const require = createRequire(resolve(playwrightPath, 'package.json'));
const { chromium } = require('playwright-core');
const resourceManifest=reviewMissingImageResource(root,file,variant ?? '/'+file,observed);
const delivery = createChromeDelivery(frozen,new Map(),'chrome-worker.mjs',resourceManifest);
const server = createServer((request, response) => {
  try {
    const url=new URL(request.url,'http://wpt.invalid');
    if(url.hash || (url.search && !allowedShadowRequest(file, variant, url.pathname, url.search))) throw Error('query resource unavailable');
    const path=decodeURIComponent(url.pathname);
    let body=frozen.get(path);
    if(!body) throw Error('resource was not declared');
    body=instrumentChromeResource(path,body);
    response.setHeader('content-type', ({'.js':'text/javascript','.xml':'application/xml','.xhtml':'application/xhtml+xml','.svg':'image/svg+xml'}[extname(path)] ?? 'text/html'));
    response.end(body);
  } catch { response.statusCode=404; response.end('missing WPT resource'); }
});
await new Promise(r=>server.listen(0,'127.0.0.1',r));
let browser;
try {
  browser=await chromium.launch({executablePath:executable,headless:true});
  const page=await browser.newPage();
  await delivery.observe(page,`http://127.0.0.1:${server.address().port}`);
  await page.goto(`http://127.0.0.1:${server.address().port}${variant ?? '/'+file}`,{waitUntil:'load'});
  if (variant) { const url=new URL(page.url()); if (url.pathname+url.search !== variant) throw new Error('shadow query URL mismatch'); }
  await page.waitForFunction(()=>window.__wptComplete!==null,null,{timeout:10000});
  const data=await page.evaluate(()=>({results:window.__wptResults,complete:window.__wptComplete}));
  const chromeDelivery=await delivery.finish();
  if(resourceManifest) { reviewMissingImageResource(root,file,variant ?? '/'+file,observed); chromeDelivery.resourceManifestChecks.after='pinned-tree-and-working-tree'; }
  process.stdout.write(JSON.stringify({file,variant:variant ?? '/'+file,browserVersion:browser.version(),resources:observed,chromeDelivery,...data}));
} finally { if(browser) await browser.close(); server.close(); }
