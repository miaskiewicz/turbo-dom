const { chromium } = require('/Users/grzegorz/.cache/codex-runtimes/codex-primary-runtime/dependencies/node/node_modules/playwright-core');
(async () => {
  const browser = await chromium.launch({executablePath:'/private/tmp/turbo-dom-chrome-158/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing',headless:true});
  try {
    const page = await browser.newPage();
    const result = await page.evaluate(() => {
      const xml = new DOMParser().parseFromString('<root/>', 'application/xml');
      const names = ['a','x','c','z','b','q','k','f','M','aa','ab','abc','abcd','abcde','abcdefghijklmnop','abcdefghijklmnopq','abcdefghijabcdefghijabcdefghijabcdefghijabcdefghij','é','ñ','Ω','Ж','名','😀'];
      const sets = [];
      for (let size=1;size<=names.length;size++) {
        sets.push(names.slice(0,size));
        sets.push(names.slice(0,size).reverse());
      }
      for (let n=0;n<24;n++) sets.push(Array.from({length:3+n%9},(_,i)=>'n'+((n*17+i*13)%101)));
      return sets.flatMap((list,index)=>['html','xml'].map(mode=>{
        const doc=mode==='xml'?xml:document;
        const data=list.map((name,i)=>`${name}="${i}"`).join(' ');
        const pi=doc.createProcessingInstruction('x',data);
        return {index,mode,input:list,output:pi.getAttributeNames()};
      }));
    });
    console.log(JSON.stringify({version:browser.version(),result}));
  } finally { await browser.close(); }
})().catch(error => { console.error(error); process.exitCode = 1; });
