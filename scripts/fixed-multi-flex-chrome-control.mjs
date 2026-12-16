import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
const args=process.argv.slice(2), arg=(name)=>args[args.indexOf(name)+1];
if(!args.includes('--chrome') || !args.includes('--out') || !process.env.PLAYWRIGHT_CORE) throw new Error('Pass --chrome PATH, --out PATH and PLAYWRIGHT_CORE');
const binarySha256=createHash('sha256').update(readFileSync(arg('--chrome'))).digest('hex');
if(binarySha256!=='61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97') throw new Error('Unexpected Chrome binary');
const {chromium}=createRequire(import.meta.url)(process.env.PLAYWRIGHT_CORE);
const browser=await chromium.launch({executablePath:arg('--chrome'),headless:true,args:['--use-mock-keychain','--password-store=basic']});
try {
 if(browser.version()!=='158.0.8127.88') throw new Error('Unexpected Chrome version');
 const page=await browser.newPage({viewport:{width:200,height:200},deviceScaleFactor:1});
 const styles="body{margin:0;height:1000px}#w{position:absolute;left:40px;top:30px}#p{display:flex;width:100px;height:80px}#a,#b{width:60px;height:80px}#b{overflow:hidden;transform:translate(1px,0px)}#f{position:fixed;left:50%;top:50%;width:20%;height:50%}#q{position:absolute;left:5px;top:7px;width:20px;height:10px}#z{position:fixed;left:0;top:250px;width:5px;height:10px}";
 const html=`<style>${styles}</style><div id=w><div id=p><div id=a></div><div id=b><div id=f></div><div id=q></div><div id=z></div></div></div></div>`;
 await page.setContent(html);
 const sample=()=>{const rects=['p','a','b','f','q'].map(id=>{const r=document.getElementById(id).getBoundingClientRect();return [r.x,r.y,r.width,r.height]});return {rects,hits:[[120,75],[142,75]].map(([x,y])=>document.elementFromPoint(x,y)?.id??'')};};
 const initial=await page.evaluate(sample);
 const extent=await page.evaluate(()=>[document.querySelector('#b').scrollWidth,document.querySelector('#b').scrollHeight]);
 await page.evaluate(()=>{scrollTo(0,20);document.querySelector('#b').scrollTop=10});
 const scrolled=await page.evaluate(()=>{const rects=['p','a','b','f','q'].map(id=>{const r=document.getElementById(id).getBoundingClientRect();return [r.x,r.y,r.width,r.height]});return {rects,hits:[[120,45],[142,45]].map(([x,y])=>document.elementFromPoint(x,y)?.id??'')}});
 const cases=[];
 for(const count of [2,3,4,5,6,7,8]) for(const ownerIndex of [...new Set([0,Math.floor(count/2),count-1])]) for(const shrink of [false,true]) {
  await page.evaluate(()=>scrollTo(0,0));
  const items=Array.from({length:count},(_,i)=>i===ownerIndex?`<div id=b style="width:40px;height:80px;transform:translate(1px,0px)"><div id=f style="position:fixed;left:50%;top:50%;width:25%;height:50%"></div></div>`:`<div style="width:40px;height:80px"></div>`).join('');
  const parentWidth=count*(shrink?24:48);
  const markup=`<body style="margin:0"><div style="display:flex;width:${parentWidth}px;height:80px">${items}</div></body>`;
  await page.setContent(markup);
  const rects=await page.evaluate(()=>['b','f'].map(id=>{const r=document.getElementById(id).getBoundingClientRect();return [r.x,r.y,r.width,r.height]}));
  cases.push({count,ownerIndex,shrink,markup,rects});
 }
 for(const gap of [0,4]) for(const direction of ['column','column-reverse']) for(const count of [2,3,4,8]) for(const ownerIndex of [0,count-1]) for(const shrink of [false,true]) {
  const items=Array.from({length:count},(_,i)=>i===ownerIndex?`<div id=b style="width:80px;height:40px;transform:translate(1px,2px)"><div id=f style="position:fixed;left:50%;top:50%;width:25%;height:50%"></div></div>`:`<div style="width:80px;height:40px"></div>`).join('');
  const markup=`<body style="margin:0"><div style="display:flex;flex-direction:${direction};width:100px;height:${count*(shrink?24:48)+gap*(count-1)}px;align-items:center;justify-content:center;${gap ? `row-gap:${gap}px` : ""}">${items}</div></body>`;
  await page.setContent(markup);
  await page.evaluate(()=>scrollTo(0,0));
  const rects=await page.evaluate(()=>['b','f'].map(id=>{const r=document.getElementById(id).getBoundingClientRect();return [r.x,r.y,r.width,r.height]}));
  cases.push({count,ownerIndex,shrink,direction,gap,markup,rects});
 }
 for(const direction of ['row','row-reverse','column','column-reverse']) for(const count of [2,4,8]) for(const ownerIndex of [0,count-1]) for(const shrink of [false,true]) {
  const column=direction.startsWith('column');
  const items=Array.from({length:count},(_,i)=>`<div id="${i===ownerIndex?'b':`b${i}`}" style="width:${column?80:40}px;height:${column?40:80}px;transform:translate(1px,2px)"><div id="${i===ownerIndex?'f':`f${i}`}" style="position:fixed;left:50%;top:50%;width:25%;height:50%"></div></div>`).join('');
  const markup=`<body style="margin:0"><div style="display:flex;flex-direction:${direction};width:${column?80:count*(shrink?24:48)}px;height:${column?count*(shrink?24:48):80}px">${items}</div></body>`;
  await page.setContent(markup);
  await page.evaluate(()=>scrollTo(0,0));
  const rects=await page.evaluate(()=>['b','f'].map(id=>{const r=document.getElementById(id).getBoundingClientRect();return [r.x,r.y,r.width,r.height]}));
  cases.push({count,ownerIndex,shrink,direction,allOwners:true,markup,rects});
 }
 await page.evaluate(()=>scrollTo(0,0));
 const plainMarkup=`<body style="margin:0"><div style="display:flex;width:100px;height:80px"><div id=a style="width:60px;height:80px"></div><div id=b style="width:60px;height:80px"></div></div></body>`;
 await page.setContent(plainMarkup);
 const plainRects=await page.evaluate(()=>['a','b'].map(id=>{const r=document.getElementById(id).getBoundingClientRect();return [r.x,r.y,r.width,r.height]}));
 writeFileSync(arg('--out'),JSON.stringify({browser:browser.version(),binarySha256,probeSha256:createHash('sha256').update(readFileSync(fileURLToPath(import.meta.url))).digest('hex'),html,styles,initial,scrolled,extent,cases,plainMarkup,plainRects},null,2)+'\n');
} finally {await browser.close()}
