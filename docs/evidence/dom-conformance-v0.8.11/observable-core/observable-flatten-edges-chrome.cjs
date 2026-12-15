const {chromium}=require('/Users/grzegorz/.cache/codex-runtimes/codex-primary-runtime/dependencies/node/node_modules/playwright-core');
(async()=>{const browser=await chromium.launch({executablePath:process.argv[2],headless:true});try{const page=await browser.newPage();console.log(JSON.stringify(await page.evaluate(async()=>{
const out={},indexes=[];let source;const stream=new Observable(s=>{source=s});stream.switchMap(function(v,i){'use strict';indexes.push([v,i,this===undefined,arguments.length]);return [v]}).subscribe(()=>{});source.next('a');source.next('b');out.switchIndexes=indexes;
const catches=[];const err=Error('x');out.catchValue=await new Observable(s=>s.error(err)).catch(function(e){'use strict';catches.push([e===err,this===undefined,arguments.length]);return [3]}).toArray();out.catchArgs=catches;
let root,first;const order=[];const outer=new Observable(s=>{root=s});const inner=new Observable(s=>{first=s;s.addTeardown(()=>order.push('old close'))});outer.switchMap(v=>{order.push('map '+v);return v===1?inner:[]}).subscribe(()=>{});root.next(1);root.next(2);out.switchOrder=order;
for(const name of ['flatMap','switchMap','catch']){try{stream[name]();out[name+'Missing']='returned'}catch(e){out[name+'Missing']=e.name}}
return out;
})));}finally{await browser.close()}})().catch(e=>{console.error(e);process.exit(1)});
