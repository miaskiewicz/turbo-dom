const {chromium}=require('/Users/grzegorz/.cache/codex-runtimes/codex-primary-runtime/dependencies/node/node_modules/playwright-core');
(async()=>{const browser=await chromium.launch({executablePath:process.argv[2],headless:true});try{const page=await browser.newPage();console.log(JSON.stringify(await page.evaluate(async()=>{
const out={},source=new Observable(s=>s.complete());out.descriptor=(()=>{const d=Object.getOwnPropertyDescriptor(Observable,'from');return[d.value.length,d.writable,d.enumerable,d.configurable]})();out.identity=Observable.from(source)===source;
for(const [name,value] of [['null',null],['number',1],['string','abc'],['symbol',Symbol()]])try{const stream=Observable.from(value);out[name]=['returned',await stream.toArray()]}catch(e){out[name]=['threw',e.name]}
const log=[];const input={get [Symbol.iterator](){log.push('get iterator');return function(){log.push('call iterator');let i=0;return{next(){log.push('next');return i++<2?{value:i,done:false}:{done:true}},return(){log.push('return');return {done:true}}}}}};const stream=Observable.from(input);log.push('constructed');out.iterable=await stream.toArray();out.iterableLog=log;
const stop=[];const stopped={ [Symbol.iterator](){let i=0;return{next(){stop.push('next');if(i>=10)throw Error('iterator cap');return{value:++i,done:false}},return(){stop.push('return');return {done:true}}}}};out.first=await Observable.from(stopped).first();out.stop=stop;
out.promise=await Observable.from(Promise.resolve(7)).toArray();async function* gen(){yield 8;yield 9}out.asyncIterable=await Observable.from(gen()).toArray();
const bad={get [Symbol.iterator](){throw Error('getter')}};try{const x=Observable.from(bad);out.bad=['returned',await x.toArray()]}catch(e){out.bad=['threw',e.name,e.message]}
return out;
})));}finally{await browser.close()}})().catch(e=>{console.error(e);process.exit(1)});
