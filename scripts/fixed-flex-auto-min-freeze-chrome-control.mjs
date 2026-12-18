import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
const args=process.argv.slice(2), arg=(name)=>args[args.indexOf(name)+1];
if (!args.includes('--chrome') || !args.includes('--out') || !process.env.PLAYWRIGHT_CORE) throw new Error('Pass --chrome, --out and PLAYWRIGHT_CORE');
const binarySha256=createHash('sha256').update(readFileSync(arg('--chrome'))).digest('hex');
if(binarySha256!=='61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97')throw new Error('Unexpected Chrome binary');
const {chromium}=createRequire(import.meta.url)(process.env.PLAYWRIGHT_CORE);
const browser=await chromium.launch({executablePath:arg('--chrome'),headless:true,args:['--use-mock-keychain','--password-store=basic']});
try {
 if(browser.version()!=='158.0.8127.88')throw new Error('Unexpected Chrome version');
 const page=await browser.newPage({viewport:{width:200,height:200},deviceScaleFactor:1}),cases=[];
 for(const count of [2,3,4,5,6,7,8])for(let owner=0;owner<count;owner++)for(const direction of ['row','row-reverse'])for(const leafWidth of [31,35,39]) {
  if(count*30-(count-1)*leafWidth<=0)continue;
  const items=Array.from({length:count},(_,i)=>i===owner?'<div id=b style="width:40px;height:80px;transform:translate(1px,0px)"><div id=f style="position:fixed;left:50%;top:50%;width:25%;height:50%"></div></div>':`<div id=s${i} style="width:40px;height:80px"><div style="width:${leafWidth}px;height:20px"></div></div>`).join('');
  const markup=`<body style="margin:0"><div style="display:flex;flex-direction:${direction};width:${count*30}px;height:80px">${items}</div></body>`;
  await page.setContent(markup);
  const rects=await page.evaluate(()=>['b','f'].map(id=>{const r=document.getElementById(id).getBoundingClientRect();return [r.x,r.y,r.width,r.height]}));
  cases.push({count,owner,direction,leafWidth,markup,rects});
 }
 for(let owner=0;owner<3;owner++)for(const direction of ['row','row-reverse'])for(const widths of [[31,29.75],[35,31],[40,35]]) {
  let sibling=0;
  const items=Array.from({length:3},(_,i)=>i===owner?'<div id=b style="width:40px;height:80px;transform:translate(1px,0px)"><div id=f style="position:fixed;left:50%;top:50%;width:25%;height:50%"></div></div>':`<div style="width:40px;height:80px"><div style="width:${widths[sibling++]}px;height:20px"></div></div>`).join('');
  const markup=`<body style="margin:0"><div style="display:flex;flex-direction:${direction};width:90px;height:80px">${items}</div></body>`;
  await page.setContent(markup);
  const rects=await page.evaluate(()=>['b','f'].map(id=>{const r=document.getElementById(id).getBoundingClientRect();return [r.x,r.y,r.width,r.height]}));
  cases.push({owner,direction,widths,markup,rects});
 }
 for(let owner=0;owner<3;owner++)for(const direction of ['row','row-reverse']) {
  const items=Array.from({length:3},(_,i)=>i===owner?'<div id=b style="width:40px;height:80px;transform:translate(1px,0px)"><div id=f style="position:fixed;left:50%;top:50%;width:25%;height:50%"></div></div>':`<div style="width:40px;height:80px;overflow:hidden"><div style="width:35px;height:20px"></div></div>`).join('');
  const markup=`<body style="margin:0"><div style="display:flex;flex-direction:${direction};width:90px;height:80px">${items}</div></body>`;
  await page.setContent(markup);
  const rects=await page.evaluate(()=>['b','f'].map(id=>{const r=document.getElementById(id).getBoundingClientRect();return [r.x,r.y,r.width,r.height]}));
  cases.push({owner,direction,overflow:'hidden',markup,rects});
 }
 for(let owner=0;owner<3;owner++)for(const direction of ['row','row-reverse']) {
  const items=Array.from({length:3},(_,i)=>i===owner?'<div id=b style="width:40px;height:80px;transform:translate(1px,0px)"><div id=f style="position:fixed;left:50%;top:50%;width:25%;height:50%"></div></div>':`<div style="width:40px;height:80px"><div style="width:35px;height:20px"></div></div>`).join('');
  const markup=`<body style="margin:0"><div style="display:flex;flex-direction:${direction};width:98px;height:80px;column-gap:4px">${items}</div></body>`;
  await page.setContent(markup);
  const rects=await page.evaluate(()=>['b','f'].map(id=>{const r=document.getElementById(id).getBoundingClientRect();return [r.x,r.y,r.width,r.height]}));
  cases.push({owner,direction,gap:4,markup,rects});
 }
 writeFileSync(arg('--out'),JSON.stringify({browser:browser.version(),binarySha256,probeSha256:createHash('sha256').update(readFileSync(fileURLToPath(import.meta.url))).digest('hex'),cases},null,2)+'\n');
} finally {await browser.close()}
