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
 for(const count of [2,3,5,8])for(const ownerIndex of [0,count-1])for(const direction of ['row','row-reverse'])for(const justify of ['flex-start','flex-end','center','space-between','space-around','space-evenly'])for(const align of ['flex-start','flex-end'])for(const shrink of [false,true]) {
  const total=count*(count+1)*8, free=2*count*(count-1)*(count+1), parentWidth=(shrink?total/2:total+free)+4*(count-1);
  const items=Array.from({length:count},(_,i)=>i===ownerIndex?`<div id=b style="width:${16*(i+1)}px;height:${40+8*i}px;transform:translate(1px,0px)"><div id=f style="position:fixed;left:50%;top:50%;width:25%;height:50%"></div></div>`:`<div style="width:${16*(i+1)}px;height:${40+8*i}px"></div>`).join('');
  const markup=`<body style="margin:0"><div style="display:flex;flex-direction:${direction};justify-content:${justify};align-items:${align};column-gap:4px;width:${parentWidth}px;height:120px">${items}</div></body>`;
  await page.setContent(markup);
  const rects=await page.evaluate(()=>['b','f'].map(id=>{const r=document.getElementById(id).getBoundingClientRect();return [r.x,r.y,r.width,r.height]}));
  cases.push({count,ownerIndex,direction,justify,align,shrink,markup,rects});
 }
 for(const direction of ['row','row-reverse'])for(const [justify,align] of [['normal','normal'],['flex-start','stretch'],['start','start'],['end','end']]) {
  if(direction==='row-reverse' && (justify==='start'||justify==='end')) continue;
  const markup=`<body style="margin:0"><div style="display:flex;flex-direction:${direction};justify-content:${justify};align-items:${align};column-gap:4px;width:144px;height:120px"><div style="width:16px;height:40px"></div><div id=b style="width:32px;height:48px;transform:translate(1px,0px)"><div id=f style="position:fixed;left:50%;top:50%;width:25%;height:50%"></div></div><div style="width:48px;height:56px"></div></div></body>`;
  await page.setContent(markup);
  const rects=await page.evaluate(()=>['b','f'].map(id=>{const r=document.getElementById(id).getBoundingClientRect();return [r.x,r.y,r.width,r.height]}));
  cases.push({count:3,ownerIndex:1,direction,justify,align,shrink:false,markup,rects});
 }
 {
  const markup=`<body style="margin:0"><div style="display:flex;justify-content:flex-end;width:999999.984375px;height:80px"><div id=b style="width:400000px;height:80px;transform:translate(1px,0px)"><div id=f style="position:fixed;left:50%;top:50%;width:25%;height:50%"></div></div><div style="width:400000px;height:80px"></div></div></body>`;
  await page.setContent(markup);
  const rects=await page.evaluate(()=>['b','f'].map(id=>{const r=document.getElementById(id).getBoundingClientRect();return [r.x,r.y,r.width,r.height]}));
  cases.push({count:2,ownerIndex:0,direction:'row',justify:'flex-end',align:'stretch',shrink:false,largePrecision:true,markup,rects});
 }
 for(const direction of ['row','row-reverse'])for(const align of ['center','flex-end']) {
  const markup=`<body style="margin:0"><div style="display:flex;flex-direction:${direction};justify-content:flex-end;align-items:${align};column-gap:4px;width:144px;height:40px"><div style="width:16px;height:80px"></div><div id=b style="width:32px;height:100px;transform:translate(1px,0px)"><div id=f style="position:fixed;left:50%;top:50%;width:25%;height:50%"></div></div><div style="width:48px;height:120px"></div></div></body>`;
  await page.setContent(markup);
  const rects=await page.evaluate(()=>['b','f'].map(id=>{const r=document.getElementById(id).getBoundingClientRect();return [r.x,r.y,r.width,r.height]}));
  cases.push({count:3,ownerIndex:1,direction,justify:'flex-end',align,shrink:false,markup,rects});
 }
 await page.evaluate(()=>scrollTo(0,0));
 const hitMarkup=`<body style="margin:0;height:1000px"><div style="position:absolute;left:40px;top:30px"><div style="display:flex;width:160px;height:120px;column-gap:10px;justify-content:space-around;align-items:flex-end"><div style="width:80px;height:80px"></div><div id=b style="width:40px;height:80px;overflow:hidden;transform:translate(1px,0px)"><div id=f style="position:fixed;left:50%;top:50%;width:20%;height:50%"></div><div id=q style="position:absolute;left:5px;top:7px;width:20px;height:10px"></div><div style="position:fixed;left:0;top:250px;width:5px;height:10px"></div></div></div></div></body>`;
 await page.setContent(hitMarkup);
 const sample=(y)=>{const rects=['b','f','q'].map(id=>{const r=document.getElementById(id).getBoundingClientRect();return [r.x,r.y,r.width,r.height]});return {rects,hits:[[177,y],[195,y]].map(([x,y])=>document.elementFromPoint(x,y)?.id??'')};};
 const initial=await page.evaluate(sample,115);
 await page.evaluate(()=>{scrollTo(0,20);document.querySelector('#b').scrollTop=10});
 const scrolled=await page.evaluate(sample,85);
 const hitCase={markup:hitMarkup,initial,scrolled};
 writeFileSync(arg('--out'),JSON.stringify({browser:browser.version(),binarySha256,probeSha256:createHash('sha256').update(readFileSync(fileURLToPath(import.meta.url))).digest('hex'),cases,hitCase},null,2)+'\n');
} finally {await browser.close()}
