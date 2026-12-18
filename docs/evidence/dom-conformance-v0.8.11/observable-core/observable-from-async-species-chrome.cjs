const {chromium}=require('/Users/grzegorz/.cache/codex-runtimes/codex-primary-runtime/dependencies/node/node_modules/playwright-core');
(async()=>{const browser=await chromium.launch({executablePath:process.argv[2],headless:true});try{const page=await browser.newPage();console.log(JSON.stringify(await page.evaluate(async()=>{
const log=[];let n=0;const input={[Symbol.asyncIterator](){return{next(){const p=Promise.resolve(n++?{done:true}:{value:4,done:false});Object.defineProperty(p,'constructor',{get(){log.push('constructor');throw Error('poison')}});return p}}}};try{return {values:await Observable.from(input).toArray(),log}}catch(e){return {error:e.name,message:e.message,log}}
})));}finally{await browser.close()}})().catch(e=>{console.error(e);process.exit(1)});
