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
// Row flex, definite main axis, literal flex factors only. One owner (transformed, fixed
// descendant), the rest are plain divs. Each case lists one item style per child; the owner
// slot picks the child index that carries transform + fixed content.
const scenarios = [
    // uniform flex:1 — 9, 12, 16 items
    {size:180,items:Array.from({length:9},()=>"flex:1")},
    {size:240,items:Array.from({length:12},()=>"flex:1")},
    {size:320,items:Array.from({length:16},()=>"flex:1")},
    // mixed grow factors — 10 items
    {size:200,items:["flex-grow:1","flex-grow:2","flex-grow:3","flex-grow:0","flex-grow:1","flex-grow:1","flex-grow:2","flex-grow:0","flex-grow:1","flex-grow:1"]},
    // mixed shrink factors — 13 items with fixed basis
    {size:260,items:Array.from({length:13},(_,i)=>`flex-basis:30px;flex-shrink:${(i%3)+1}`)},
    // 16 items at the cap edge, literal basis + grow
    {size:320,items:Array.from({length:16},(_,i)=>`flex-basis:${10+i}px;flex-grow:1`)},
    // mixed zero-grow + flex:1
    {size:200,items:["flex:1","flex-grow:0;width:10px","flex:1","flex:1","flex-grow:0;width:10px","flex:1","flex:1","flex:1","flex:1","flex:1"]},
];
try {
    if (browser.version() !== "158.0.8127.88") throw new Error("Chrome version mismatch");
    const page = await browser.newPage({viewport:{width:480,height:400},deviceScaleFactor:1});
    const cases = [];
    for (const direction of ["row","row-reverse"])
        for (const scenario of scenarios)
            for (const owner of [0, Math.floor(scenario.items.length / 2), scenario.items.length - 1]) {
                const items = scenario.items.map((style,i)=>`<div ${i===owner?'id=p':''} style="width:40px;height:40px;${style};${i===owner?'transform:translate(1px,2px)':''}">${i===owner?`<div id=f style="position:fixed;left:50%;top:50%;width:25%;height:50%"></div>`:''}</div>`).join("");
                const html = `<!doctype html><body style="margin:0;height:1000px"><div style="position:absolute;left:40px;top:30px;display:flex;flex-direction:${direction};width:${scenario.size}px;height:80px">${items}</div></body>`;
                await page.setContent(html);
                await page.evaluate(()=>scrollTo(0,0));
                const sample = ()=>{const rects=["p","f"].map(id=>{const r=document.getElementById(id).getBoundingClientRect();return [r.x,r.y,r.width,r.height];});const r=document.getElementById("f").getBoundingClientRect();return {rects,hit:document.elementFromPoint(r.x+r.width/2,r.y+r.height/2)?.id||""};};
                const initial = await page.evaluate(sample);
                await page.evaluate(()=>scrollTo(0,20));
                const scrolled = await page.evaluate(sample);
                cases.push({direction,scenario,owner,html,initial,scrolled});
            }
    writeFileSync(values.out,JSON.stringify({browser:browser.version(),executableSha256,probeSha256:hash(readFileSync(new URL(import.meta.url))),cases},null,2)+"\n",{flag:"wx"});
} finally { await browser.close(); }
