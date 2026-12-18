const { chromium } = require('/Users/grzegorz/.cache/codex-runtimes/codex-primary-runtime/dependencies/node/node_modules/playwright-core');
(async () => {
  const browser = await chromium.launch({executablePath:'/private/tmp/turbo-dom-chrome-158/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing',headless:true});
  try {
    const page = await browser.newPage();
    const result = await page.evaluate(() => {
      const xml = new DOMParser().parseFromString('<root/>', 'application/xml');
      const lengths=[3,4,7,8,16,17,32,33,48,49,96,97,128,256];
      const sets=[];
      for(const size of lengths) for(const count of [3,7,17]) {
        const names=Array.from({length:count},(_,i)=>'n'+'a'.repeat(size-3)+String(i).padStart(2,'0'));
        sets.push(names, [...names].reverse());
      }
      const collisions=['key21','key24','key107','key149','key169','key213','key246','key248','key267','key275','key276','key316','key328','key340','key378','key384','key477','key485','key515','key653'];
      for(const count of [4,8,12,20]) sets.push(collisions.slice(0,count),collisions.slice(0,count).reverse());
      sets.push(['é','ñ','ÿ','Ω','Ж','名','😀','𐐀'],['𐐀','😀','名','Ж','Ω','ÿ','ñ','é']);
      sets.push(['aé','éa','x😀','😀x','a😀b','Ωabc','é😀x','x名y'],['x名y','é😀x','Ωabc','a😀b','😀x','x😀','éa','aé']);
      return sets.flatMap((list,index)=>['html','xml'].flatMap(mode=>{
        const doc=mode==='xml'?xml:document;
        const data=list.map((name,i)=>`${name}="${i}"`).join(' ');
        const pi=doc.createProcessingInstruction('x',data);
        const rows=[{index,mode,input:list,output:pi.getAttributeNames()}];
        if(list.length>2){pi.removeAttribute(list[1]);const input=pi.getAttributeNames();rows.push({index,mode:mode+'-clone',input,output:pi.cloneNode().getAttributeNames()});}
        return rows;
      }));
    });
    console.log(JSON.stringify({version:browser.version(),result}));
  } finally { await browser.close(); }
})().catch(error => { console.error(error); process.exitCode = 1; });
