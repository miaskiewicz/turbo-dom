import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
const args=process.argv.slice(2),arg=(name)=>args[args.indexOf(name)+1];
if(!args.includes('--chrome')||!args.includes('--out')||!process.env.PLAYWRIGHT_CORE)throw new Error('Pass --chrome PATH, --out PATH and PLAYWRIGHT_CORE');
const binarySha256=createHash('sha256').update(readFileSync(arg('--chrome'))).digest('hex');
if(binarySha256!=='61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97')throw new Error('Unexpected Chrome binary');
const {chromium}=createRequire(import.meta.url)(process.env.PLAYWRIGHT_CORE);
const browser=await chromium.launch({executablePath:arg('--chrome'),headless:true,args:['--use-mock-keychain','--password-store=basic']});
try {
 if(browser.version()!=='158.0.8127.88')throw new Error('Unexpected Chrome version');
 const page=await browser.newPage({viewport:{width:200,height:200},deviceScaleFactor:1}),cases=[];
 for(const count of [2,3,4])for(const ownerIndex of [0,count-1])for(const direction of ['row','row-reverse'])for(const leaves of [1,2]) {
  const items=Array.from({length:count},(_,i)=>i===ownerIndex?`<div id=b style="width:40px;height:80px;transform:translate(1px,0px)"><div id=f style="position:fixed;left:50%;top:50%;width:25%;height:50%"></div></div>`:`<div style="width:40px;height:80px">${Array.from({length:leaves},()=>'<div style="width:56px;height:96px"></div>').join('')}</div>`).join('');
  const parentWidth=count*40+4*(count-1)+16*(count+1);
  const markup=`<body style="margin:0"><div style="display:flex;flex-direction:${direction};justify-content:space-evenly;column-gap:4px;width:${parentWidth}px;height:80px">${items}</div></body>`;
  await page.setContent(markup);
  const rects=await page.evaluate(()=>['b','f'].map(id=>{const r=document.getElementById(id).getBoundingClientRect();return [r.x,r.y,r.width,r.height]}));
  cases.push({count,ownerIndex,direction,leaves,markup,rects});
 }
 await page.evaluate(()=>scrollTo(0,0));
 const hitMarkup=`<body style="margin:0;height:1000px"><div style="position:absolute;left:40px;top:30px"><div style="display:flex;width:140px;height:80px;column-gap:10px"><div id=a style="width:80px;height:80px"><div id=leaf style="width:120px;height:80px;background:red"></div></div><div id=b style="width:40px;height:80px;overflow:hidden;transform:translate(1px,0px)"><div id=f style="position:fixed;left:50%;top:50%;width:25%;height:50%;background:blue"></div><div id=q style="position:absolute;left:5px;top:7px;width:20px;height:10px"></div><div style="position:fixed;left:0;top:250px;width:5px;height:10px"></div></div></div></div></body>`;
 await page.setContent(hitMarkup);
 const sample=(y)=>{const rects=['a','leaf','b','f','q'].map(id=>{const r=document.getElementById(id).getBoundingClientRect();return [r.x,r.y,r.width,r.height]});return {rects,hits:[[155,y],[175,y]].map(([x,y])=>document.elementFromPoint(x,y)?.id??'')};};
 const initial=await page.evaluate(sample,75);
 await page.evaluate(()=>{scrollTo(0,20);document.querySelector('#b').scrollTop=10});
 const scrolled=await page.evaluate(sample,45);
 const hitCase={markup:hitMarkup,initial,scrolled};
 const siblingCases=[];
 for(const overflow of ['visible','hidden']) {
  await page.evaluate(()=>scrollTo(0,0));
  const markup=`<body style="margin:0;height:1000px"><div style="position:absolute;left:40px;top:30px"><div style="display:flex;width:140px;height:80px;column-gap:10px"><div id=a style="width:80px;height:80px;${overflow==='hidden'?'overflow:hidden':''}"><div id=leaf style="width:120px;height:120px;background:red"></div></div><div id=b style="width:40px;height:80px;transform:translate(1px,0px)"><div id=f style="position:fixed;left:50%;top:50%;width:25%;height:50%"></div></div></div></div></body>`;
  await page.setContent(markup);
  const extent=await page.evaluate(()=>[document.querySelector('#a').scrollWidth,document.querySelector('#a').scrollHeight]);
  const hit=await page.evaluate(()=>document.elementFromPoint(125,35)?.id??'');
  siblingCases.push({overflow,markup,extent,hit});
 }
 writeFileSync(arg('--out'),JSON.stringify({browser:browser.version(),binarySha256,probeSha256:createHash('sha256').update(readFileSync(fileURLToPath(import.meta.url))).digest('hex'),cases,hitCase,siblingCases},null,2)+'\n');
} finally {await browser.close()}
