import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";
const { values } = parseArgs({options:{chrome:{type:"string"},out:{type:"string"}}});
if (!values.chrome || !values.out || !process.env.PLAYWRIGHT_CORE) throw new Error("Pass --chrome, --out, and PLAYWRIGHT_CORE");
const hash = (data) => createHash("sha256").update(data).digest("hex");
const executableSha256 = hash(readFileSync(values.chrome));
if (executableSha256 !== "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97") throw new Error("Chrome pin mismatch");
const { chromium } = createRequire(import.meta.url)(process.env.PLAYWRIGHT_CORE);
const browser = await chromium.launch({executablePath:values.chrome,headless:true});
const inputs=[
 {css:"gap:4px",row:4,column:4},
 {css:"gap:4px 8px",row:4,column:8},
 {css:"column-gap:8px;gap:4px",row:4,column:4},
 {css:"gap:4px;column-gap:8px",row:4,column:8},
 {css:"row-gap:6px;gap:4px 8px",row:4,column:8},
 {css:"gap:4px 8px;row-gap:6px",row:6,column:8},
 {css:"column-gap:8px!important;gap:4px",row:4,column:8},
 {css:"gap:4px!important;column-gap:8px",row:4,column:4},
 {css:"gap:inherit",row:12,column:16,parent:"gap:12px 16px"},
 {css:"gap:initial",row:0,column:0},
 {css:"gap:unset",row:0,column:0},
 {css:"column-gap:8px;row-gap:6px;gap:revert",row:0,column:0},
 {css:"gap:4px 8px 12px",row:0,column:0},
 {css:"column-gap:8px;gap:4px 8px 12px",row:0,column:8},
 {css:"grid-gap:4px 8px",row:4,column:8},
 {css:"gap:0.5px 1.25px",row:0.5,column:1.25},
 {css:"column-gap:8px;gap:4px\u00a0",row:0,column:8},
 {css:"column-gap:8px;grid-gap:4px\u00a0",row:0,column:8},
];
try {
 if(browser.version()!=="158.0.8127.88")throw new Error("Chrome version mismatch");
 const page=await browser.newPage({viewport:{width:240,height:200},deviceScaleFactor:1}),cases=[];
 for(const input of inputs) {
  const items=Array.from({length:4},(_,i)=>`<div ${i===3?'id=p':''} style="width:50px;height:30px;${i===3?'transform:translate(1px,2px)':''}">${i===3?'<div id=f style="position:fixed;left:50%;top:50%;width:25%;height:50%"></div>':''}</div>`).join('');
  const html=`<!doctype html><body style="margin:0;height:1000px"><div style="position:absolute;left:40px;top:30px;${input.parent||''}"><div id=g style="display:grid;width:${100+input.column}px;grid-template-columns:50px 50px;grid-template-rows:30px 30px;${input.css}">${items}</div></div></body>`;
  await page.setContent(html);
  await page.evaluate(()=>scrollTo(0,0));
  const computed=await page.evaluate(()=>{const s=getComputedStyle(document.getElementById('g'));return {row:s.rowGap,column:s.columnGap};});
  const sample=()=>{const rects=['p','f'].map(id=>{const r=document.getElementById(id).getBoundingClientRect();return [r.x,r.y,r.width,r.height];});const r=document.getElementById('f').getBoundingClientRect();return {rects,hit:document.elementFromPoint(r.x+r.width/2,r.y+r.height/2)?.id||''};};
  const initial=await page.evaluate(sample);
  await page.evaluate(()=>scrollTo(0,20));
  const scrolled=await page.evaluate(sample);
  cases.push({...input,html,computed,initial,scrolled});
 }
 writeFileSync(values.out,JSON.stringify({browser:browser.version(),executableSha256,probeSha256:hash(readFileSync(new URL(import.meta.url))),cases},null,2)+"\n",{flag:"wx"});
} finally {await browser.close();}
