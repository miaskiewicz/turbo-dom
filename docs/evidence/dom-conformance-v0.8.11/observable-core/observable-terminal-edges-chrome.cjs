const {chromium}=require('/Users/grzegorz/.cache/codex-runtimes/codex-primary-runtime/dependencies/node/node_modules/playwright-core');
(async()=>{const browser=await chromium.launch({executablePath:process.argv[2],headless:true});try{const page=await browser.newPage();console.log(JSON.stringify(await page.evaluate(async()=>{
const out={};const describe=async p=>{try{return ['ok',await p]}catch(e){return ['error',e?.name||null,String(e?.message??e)]}};const source=new Observable(s=>{s.next(1);s.complete()});
for(const method of ['every','first','reduce'])try{out['brand-'+method]=['returned',await describe(Observable.prototype[method].call({},()=>true))]}catch(e){out['brand-'+method]=['threw',e.name]}
const controller=new AbortController();let started=0,reads=0;const cold=new Observable(()=>started++);out.getterAbort=await describe(cold.first({get signal(){reads++;controller.abort('getter');return controller.signal}}));out.getterState=[reads,started];
let err=new Error('bad getter');out.getterThrow=await describe(cold.first({get signal(){throw err}}));out.invalidOption=await describe(cold.first(1));out.invalidSignal=await describe(cold.first({signal:{}}));
const seen=[];out.reduction=await describe(new Observable(s=>{s.next(4);s.next(7);s.complete()}).reduce((a,v,i)=>{seen.push([a,v,i]);return a+v},undefined));out.reducer=seen;
const saved=globalThis.Promise,abort=AbortController.prototype.abort,apply=Reflect.apply;let poisoned;try{globalThis.Promise=function(){throw Error('poison Promise')};AbortController.prototype.abort=function(){throw Error('poison abort')};Reflect.apply=function(){throw Error('poison apply')};poisoned=source.first()}finally{globalThis.Promise=saved;AbortController.prototype.abort=abort;Reflect.apply=apply}out.poison=await describe(poisoned);
return out;
})));}finally{await browser.close()}})().catch(e=>{console.error(e);process.exit(1)});
