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
const scenarios = [
    {size:100,widths:[60,60],fixedWidth:'20%',items:["flex:1",""]},
    {size:100,widths:[60,60],fixedWidth:'20%',items:["","flex:1"]},
    {size:100,widths:[60,60],fixedWidth:'20%',items:["",""],flow:true},
    {size:160,items:["flex:1","flex:3"]},
    {size:120,items:["flex:auto","flex:none"]},
    {size:128,items:["flex-grow:2!important;flex:1 1 40px","flex:1 1 40px"]},
    {size:120,items:["flex:2 3 20px;flex-basis:auto","flex:0 1 60px"]},
    {size:80,items:["flex:none","flex:none"]},
    {size:120,items:["flex:0","flex:1"]},
    {size:120,items:["flex:1 1 20px","flex:1 1 20px"],flow:true},
    {size:120,items:["flex:1 1 20px","flex:1 1 20px"],flow:true,alias:true},
    {size:120,items:["flex-grow:0"],justify:"space-between"},
    {size:80,items:["",""],heights:[10,30]},
    {size:120,items:["flex-grow:1"],justify:"center"},
    {size:120,items:["flex-grow:1","flex-grow:1"]},
    {size:160,items:["flex-grow:1","flex-grow:3"]},
    {size:120,items:["flex-grow:0.25","flex-grow:0.25"],justify:"center"},
    {size:48,items:["flex-shrink:1","flex-shrink:3"]},
    {size:64,items:["flex-shrink:0","flex-shrink:1"]},
    {size:48,items:["flex-shrink:0.25","flex-shrink:0.25"]},
    {size:80,items:["flex-basis:0px;flex-grow:1","flex-basis:0px;flex-grow:1"]},
    {size:120,items:["flex-basis:20px;flex-grow:1","flex-basis:60px;flex-grow:1"]},
    {size:40,items:["flex-basis:60px","flex-basis:20px"]},
    {size:20,items:["flex-basis:10px;flex-shrink:10","flex-basis:70px;flex-shrink:1"]},
    {size:48,items:["flex-shrink:0","flex-shrink:0"]},
    {size:120,items:["flex-grow:1",""]},
    {size:48,items:["flex-shrink:0",""]},
    {size:63,items:["flex-basis:10.5px;flex-grow:1","flex-basis:20.5px;flex-grow:1"]},
    {size:64,items:["flex-basis:auto","flex-basis:auto"]},
    {size:128,items:["flex-grow:0","flex-grow:0"],justify:"space-between"},
];
try {
    if (browser.version() !== "158.0.8127.88") throw new Error("Chrome version mismatch");
    const page = await browser.newPage({viewport:{width:240,height:200},deviceScaleFactor:1});
    const cases = [];
    for (const display of ["flex","inline-flex"])
    for (const autoHeight of [false,true])
    for (const direction of ["row","row-reverse","column","column-reverse"])
        for (const scenario of scenarios)
            for (const owner of scenario.items.map((_,i)=>i)) {
                const column=direction.startsWith("column");
                if(display==='flex' && column && scenario.items.length===1 && (autoHeight || scenario.justify!=='center'))continue;
                const items=scenario.items.map((style,i)=>`<div ${i===owner?'id=p':''} style="width:${column?80:(scenario.widths?.[i]||40)}px;height:${column?40:(scenario.heights?.[i]||80)}px;${style};${i===owner?'transform:translate(1px,2px)':''}">${i===owner?`<div id=f style="position:fixed;left:50%;top:50%;width:${scenario.fixedWidth||'25%'};height:50%"></div>`:''}</div>`).join("");
                const html=`<!doctype html><body style="margin:0;height:1000px">${display==='inline-flex'?'<div style="position:absolute;left:40px;top:30px">':''}<div style="${display==='flex'?'position:absolute;left:40px;top:30px;':''}display:${display};flex-direction:${direction};width:${column?80:scenario.size}px;height:${autoHeight ? "auto" : `${column?scenario.size:80}px`};justify-content:${scenario.justify||'flex-start'};${scenario.flow?`${scenario.alias?'-webkit-':''}flex-flow:${direction} nowrap;`:''}">${items}</div>${display==='inline-flex'?'</div>':''}</body>`;
                await page.setContent(html);
                await page.evaluate(()=>scrollTo(0,0));
                const sample=()=>{const rects=["p","f"].map(id=>{const r=document.getElementById(id).getBoundingClientRect();return [r.x,r.y,r.width,r.height];});const r=document.getElementById("f").getBoundingClientRect();return {rects,hit:document.elementFromPoint(r.x+r.width/2,r.y+r.height/2)?.id||""};};
                const initial=await page.evaluate(sample);
                await page.evaluate(()=>scrollTo(0,20));
                const scrolled=await page.evaluate(sample);
                cases.push({display,direction,scenario,owner,autoHeight,html,initial,scrolled});
            }
    writeFileSync(values.out,JSON.stringify({browser:browser.version(),executableSha256,probeSha256:hash(readFileSync(new URL(import.meta.url))),cases},null,2)+"\n",{flag:"wx"});
} finally { await browser.close(); }
