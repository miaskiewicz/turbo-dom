const {chromium}=require('/Users/grzegorz/.cache/codex-runtimes/codex-primary-runtime/dependencies/node/node_modules/playwright-core');
(async()=>{const browser=await chromium.launch({executablePath:'/private/tmp/turbo-dom-chrome-158/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing',headless:true});try{const page=await browser.newPage();console.log(JSON.stringify({version:browser.version(),result:await page.evaluate(()=>{
 const log=[];const a=new AbortController();a.abort('x');let s;const obs=new Observable(x=>{s=x;log.push(['called',x.active,x.signal.aborted,x.signal.reason]);x.addTeardown(()=>log.push('teardown'));x.next(1);x.complete();});obs.subscribe({next:v=>log.push(['next',v]),complete:()=>log.push('complete')},{signal:a.signal});log.push(['after',s.active,s.signal.reason]);
 let first,second,starts=0;const shared=new Observable(x=>{starts++;if(!first)first=x;else second=x;log.push(['open',starts,x.active]);});shared.subscribe(()=>{});shared.subscribe(()=>{}, {signal:a.signal});log.push(['share',starts,first.active]);
 return {log};
})}));}finally{await browser.close()}})().catch(e=>{console.error(e);process.exitCode=1});
