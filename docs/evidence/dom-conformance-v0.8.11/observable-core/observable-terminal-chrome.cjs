const {chromium}=require('/Users/grzegorz/.cache/codex-runtimes/codex-primary-runtime/dependencies/node/node_modules/playwright-core');
(async()=>{const browser=await chromium.launch({executablePath:process.argv[2],headless:true});try{const page=await browser.newPage();console.log(JSON.stringify(await page.evaluate(async()=>{
const out={};const describe=async p=>{try{return ['ok',await p]}catch(e){return ['error',e?.name,String(e?.message)]}};
for(const name of ['every','find','first','last','reduce','forEach','toArray']){const d=Object.getOwnPropertyDescriptor(Observable.prototype,name);out[name+'Descriptor']=[d.value.length,d.writable,d.enumerable,d.configurable];}
const empty=new Observable(s=>s.complete());for(const name of ['first','last','toArray'])out['empty-'+name]=await describe(empty[name]());
out.emptyReduce=await describe(empty.reduce((a,b)=>a+b));out.emptyEvery=await describe(empty.every(()=>false));out.emptyFind=await describe(empty.find(()=>true));
const calls=[];const stream=new Observable(s=>{s.addTeardown(()=>calls.push('teardown'));for(let i=1;i<=3;i++){calls.push(['before',i,s.active]);s.next(i);calls.push(['after',i,s.active]);}s.complete()});out.find=await describe(stream.find((v,i)=>{calls.push(['predicate',v,i]);return v===2}));out.findCalls=calls;
for(const name of ['every','find','reduce','forEach']){try{const v=empty[name]();out[name+'Missing']=['returned',await describe(v)];}catch(e){out[name+'Missing']=['threw',e.name]}}
const ac=new AbortController();ac.abort('reason');let started=0,active;const source=new Observable(s=>{started++;active=s.active});out.aborted=await describe(source.first({signal:ac.signal}));out.abortedSource=[started,active];
const reducer=[];out.reduce=await describe(new Observable(s=>{s.next('a');s.next('b');s.complete()}).reduce((a,b,i)=>{reducer.push([a,b,i]);return a+b}));out.reducer=reducer;
return out;
})));}finally{await browser.close()}})().catch(e=>{console.error(e);process.exit(1)});
