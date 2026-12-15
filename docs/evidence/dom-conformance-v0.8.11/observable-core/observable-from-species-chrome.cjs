const {chromium}=require('/Users/grzegorz/.cache/codex-runtimes/codex-primary-runtime/dependencies/node/node_modules/playwright-core');
(async()=>{const browser=await chromium.launch({executablePath:process.argv[2],headless:true});try{const page=await browser.newPage();console.log(JSON.stringify(await page.evaluate(async()=>{
const out={},describe=async p=>{try{return ['ok',await p]}catch(e){return ['error',e?.name||null,String(e?.message??e)]}};const log=[];
const p=Promise.resolve(3);Object.defineProperty(p,'constructor',{get(){log.push('constructor');throw Error('constructor poison')}});out.poison=await describe(Observable.from(p).toArray());out.poisonLog=log;
const f=document.createElement('iframe');document.body.append(f);const child=f.contentWindow;const foreign=child.Promise.resolve(7);out.foreign=await describe(Observable.from(foreign).toArray());const inherited=child.Observable.from(Observable.from([4]));out.foreignIdentity=inherited instanceof Observable;f.remove();
const getter=[];const input={get [Symbol.asyncIterator](){getter.push('async');return undefined},get [Symbol.iterator](){getter.push('sync');return undefined},then(){getter.push('then')}};try{Observable.from(input);out.thenable='accepted'}catch(e){out.thenable=e.name}out.getter=getter;return out;
})));}finally{await browser.close()}})().catch(e=>{console.error(e);process.exit(1)});
