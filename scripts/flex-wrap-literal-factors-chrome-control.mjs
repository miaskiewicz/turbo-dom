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
// Row flex, definite main axis, flex-wrap:wrap, literal flex factors only.
// Container narrow enough to wrap into 2-3 rows. Each case lists one item
// style per child; the owner slot picks the child index that carries
// transform + fixed descendant.
const scenarios = [
    // 9 items, uniform flex:1 1 60px, parent 180 -> 3 per row, 3 rows
    {size:180,height:160,items:Array.from({length:9},()=>"flex:1 1 60px")},
    // 12 items, uniform flex:1 1 60px, parent 240 -> 4 per row, 3 rows
    {size:240,height:160,items:Array.from({length:12},()=>"flex:1 1 60px")},
    // 16 items at cap edge, uniform flex:1 1 80px, parent 320 -> 4 per row, 4 rows
    {size:320,height:200,items:Array.from({length:16},()=>"flex:1 1 80px")},
    // 10 items, mixed grow factors, uniform basis 60px
    {size:260,height:120,items:["flex-basis:60px;flex-grow:1","flex-basis:60px;flex-grow:2","flex-basis:60px;flex-grow:3","flex-basis:60px;flex-grow:0","flex-basis:60px;flex-grow:1","flex-basis:60px;flex-grow:1","flex-basis:60px;flex-grow:2","flex-basis:60px;flex-grow:0","flex-basis:60px;flex-grow:1","flex-basis:60px;flex-grow:1"]},
    // 13 items, mixed shrink (each row shrinks independently)
    {size:300,height:160,items:Array.from({length:13},(_,i)=>`flex-basis:80px;flex-shrink:${(i%3)+1}`)},
];
try {
    if (browser.version() !== "158.0.8127.88") throw new Error("Chrome version mismatch");
    const page = await browser.newPage({viewport:{width:480,height:800},deviceScaleFactor:1});
    const cases = [];
    for (const direction of ["row"])
        for (const [scenarioIdx, scenario] of scenarios.entries())
            for (const owner of [0, Math.floor(scenario.items.length / 2), scenario.items.length - 1]) {
                const items = scenario.items.map((style,i)=>`<div ${i===owner?'id=p':''} style="width:40px;height:40px;${style};${i===owner?'transform:translate(1px,2px)':''}">${i===owner?`<div id=f style="position:fixed;left:50%;top:50%;width:25%;height:50%"></div>`:''}</div>`).join("");
                const html = `<!doctype html><body style="margin:0;height:1200px"><div style="position:absolute;left:40px;top:30px;display:flex;flex-wrap:wrap;flex-direction:${direction};width:${scenario.size}px;height:${scenario.height}px">${items}</div></body>`;
                await page.setContent(html);
                await page.evaluate(()=>scrollTo(0,0));
                const sample = ()=>{const rects=["p","f"].map(id=>{const r=document.getElementById(id).getBoundingClientRect();return [r.x,r.y,r.width,r.height];});const r=document.getElementById("f").getBoundingClientRect();return {rects,hit:document.elementFromPoint(r.x+r.width/2,r.y+r.height/2)?.id||""};};
                const initial = await page.evaluate(sample);
                await page.evaluate(()=>scrollTo(0,20));
                const scrolled = await page.evaluate(sample);
                cases.push({direction,scenarioIdx,owner,html,initial,scrolled});
            }
    writeFileSync(values.out,JSON.stringify({browser:browser.version(),executableSha256,probeSha256:hash(readFileSync(new URL(import.meta.url))),cases},null,2)+"\n",{flag:"wx"});
} finally { await browser.close(); }
