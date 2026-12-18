import {createHash} from 'node:crypto';
import {readFileSync,writeFileSync} from 'node:fs';
import {createRequire} from 'node:module';
const args=process.argv.slice(2),get=n=>args[args.indexOf(n)+1];
if(!args.includes('--chrome')||!args.includes('--out')||!process.env.PLAYWRIGHT_CORE)throw Error('Pass --chrome, --out and PLAYWRIGHT_CORE');
const require=createRequire(import.meta.url),{chromium}=require(process.env.PLAYWRIGHT_CORE),chrome=get('--chrome');
const sha=x=>createHash('sha256').update(x).digest('hex'),probe='crates/turbo-dom-browser-env/src/dom_error_probe.js',collector='scripts/dom-error-chrome-control.mjs';
const test={source:'dom/historical.html',variant:'/dom/historical.html',subtest:'Historical DOM features must be removed: DOMError',revision:'e4262470e942d456c363f674c6b5eec749845aca',sourceSha256:'2f7a68508cbe641d5241fae0901a26dd4bdc6be1a4f94f0324f235e5e18d2f69'};
const launchArgs=['--use-mock-keychain','--password-store=basic'],browser=await chromium.launch({executablePath:chrome,headless:true,args:launchArgs});
try{const page=await browser.newPage(),surface=JSON.parse(await page.evaluate(readFileSync(probe,'utf8')));const data={schema:1,chromeVersion:await browser.version(),chromeExecutableSha256:sha(readFileSync(chrome)),collector:{path:collector,sha256:sha(readFileSync(collector))},probe:{path:probe,sha256:sha(readFileSync(probe))},launchArgs,controls:[{id:'legacy-domerror',test,standardExpected:{present:false},chromeObserved:{present:surface.descriptor[0]==='function'}}],surface};writeFileSync(get('--out'),JSON.stringify(data,null,2)+'\n',{flag:'wx'});}finally{await browser.close()}
