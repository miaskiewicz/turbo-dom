import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
const args=process.argv.slice(2), get=name=>args[args.indexOf(name)+1];
if (!args.includes('--chrome') || !args.includes('--out') || !process.env.PLAYWRIGHT_CORE) throw Error('Pass --chrome, --out and PLAYWRIGHT_CORE');
const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
const executableHash=sha(readFileSync(get('--chrome')));
if(executableHash!=='61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97') throw Error('Chrome executable mismatch');
const {chromium}=createRequire(import.meta.url)(process.env.PLAYWRIGHT_CORE);
const browser=await chromium.launch({executablePath:get('--chrome'),headless:true,args:['--use-mock-keychain','--password-store=basic']});
try {
 const version=await browser.version();if(version!=='158.0.8127.88') throw Error('Chrome version mismatch');
 const page=await browser.newPage();
 const cases=await page.evaluate(()=>[true,false].flatMap(bubbles=>[false,true].map(captureFirst=>{
   const target=new EventTarget(),calls=[];
   const add=(capture)=>target.addEventListener('probe',e=>calls.push({kind:capture?'capturing':'bubbling',phase:e.eventPhase}),capture);
   add(captureFirst);add(!captureFirst);target.dispatchEvent(new Event('probe',{bubbles}));
   return {bubbles,captureFirst,calls};
 })));
 const test={source:'dom/events/Event-dispatch-order-at-target.html',variant:'/dom/events/Event-dispatch-order-at-target.html',subtest:'Listeners are invoked in correct order (AT_TARGET phase) on EventTarget',revision:'e4262470e942d456c363f674c6b5eec749845aca',sourceSha256:'bd71385b4ba37db435e2abd4dfb2a1f63824e63ccba3e08d010abc812eb47e68'};
 const observed=cases.find(x=>x.bubbles&&!x.captureFirst).calls.map(x=>x.kind);
 writeFileSync(get('--out'),JSON.stringify({schema:1,chromeVersion:version,chromeExecutableSha256:executableHash,collector:{path:'scripts/event-target-order-chrome-control.mjs',sha256:sha(readFileSync(fileURLToPath(import.meta.url)))},controls:[{id:'standalone-eventtarget-order',test,standardExpected:{order:['capturing','bubbling']},chromeObserved:{order:observed}}],cases},null,2)+'\n',{flag:'wx'});
}finally{await browser.close()}
