import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
const args=process.argv.slice(2), get=n=>args[args.indexOf(n)+1];
if(!args.includes('--chrome')||!args.includes('--out')||!process.env.PLAYWRIGHT_CORE) throw Error('Pass --chrome, --out and PLAYWRIGHT_CORE');
const require=createRequire(import.meta.url), {chromium}=require(process.env.PLAYWRIGHT_CORE), chrome=get('--chrome');
const sha=x=>createHash('sha256').update(x).digest('hex'), probe='crates/turbo-dom-browser-env/src/svg_selector_case_probe.js', collector='scripts/svg-selector-case-chrome-control.mjs';
const launchArgs=['--use-mock-keychain','--password-store=basic'], browser=await chromium.launch({executablePath:chrome,headless:true,args:launchArgs});
try {
  const page=await browser.newPage(), surface=await page.evaluate(readFileSync(probe,'utf8'));
  const test={kind:'direct',id:'foreign-attribute-selector-case'};
  const data={schema:1,chromeVersion:await browser.version(),chromeExecutableSha256:sha(readFileSync(chrome)),collector:{path:collector,sha256:sha(readFileSync(collector))},probe:{path:probe,sha256:sha(readFileSync(probe))},launchArgs,controls:[{id:test.id,test,standardExpected:{lowercaseSelector:false},chromeObserved:{lowercaseSelector:surface.single[0]}}],surface};
  writeFileSync(get('--out'),JSON.stringify(data,null,2)+'\n',{flag:'wx'});
} finally { await browser.close(); }
