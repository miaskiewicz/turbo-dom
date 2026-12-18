import {createHash} from 'node:crypto';
import {readFileSync,writeFileSync} from 'node:fs';
import {createRequire} from 'node:module';
const args=process.argv.slice(2),get=n=>args[args.indexOf(n)+1];
if(!args.includes('--chrome')||!args.includes('--out')||!process.env.PLAYWRIGHT_CORE)throw Error('Pass --chrome, --out and PLAYWRIGHT_CORE');
const require=createRequire(import.meta.url),{chromium}=require(process.env.PLAYWRIGHT_CORE),chrome=get('--chrome');
const sha=x=>createHash('sha256').update(x).digest('hex'),probe='crates/turbo-dom-browser-env/src/attr_prefix_chrome_probe.js',collector='scripts/attr-prefix-chrome-control.mjs';
const test={source:'dom/nodes/Element-setAttributeNodeNS.html',variant:'/dom/nodes/Element-setAttributeNodeNS.html',subtest:'Replacing an attribute prefix preserves name lookup order with namespacedFirst=false',revision:'e4262470e942d456c363f674c6b5eec749845aca',sourceSha256:'504910d5b18eaa58d3401c1e8cbd3f7da1f76091defc93a8f69e100e2c4663c1'};
const launchArgs=['--use-mock-keychain','--password-store=basic'],browser=await chromium.launch({executablePath:chrome,headless:true,args:launchArgs});
try{const page=await browser.newPage(),surface=JSON.parse(await page.evaluate(readFileSync(probe,'utf8')));const data={schema:1,chromeVersion:await browser.version(),chromeExecutableSha256:sha(readFileSync(chrome)),collector:{path:collector,sha256:sha(readFileSync(collector))},probe:{path:probe,sha256:sha(readFileSync(probe))},launchArgs,controls:[{id:'attribute-node-prefix',test,standardExpected:{oldLookup:null},chromeObserved:{oldLookup:surface.order[0].after[0]}},{id:'attribute-null-namespace-priority',test:{kind:'direct',id:'attribute-null-namespace-priority'},standardExpected:{value:'namespaced'},chromeObserved:{value:surface.priority[0][2]}}],surface};writeFileSync(get('--out'),JSON.stringify(data,null,2)+'\n',{flag:'wx'});}finally{await browser.close()}
