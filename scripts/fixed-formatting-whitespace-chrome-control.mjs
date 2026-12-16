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
try {
    if (browser.version() !== "158.0.8127.88") throw new Error("Chrome version mismatch");
    const page = await browser.newPage({viewport:{width:240,height:200},deviceScaleFactor:1});
    const inputs=[];
    for (const kind of ["flex","grid"]) for (const direction of (kind==="flex" ? ["row","column"] : ["row"])) for (const count of [1,2,4]) for (const pre of [false,true]) for (const tag of ["div","span"]) inputs.push({kind,direction,count,pre,tag});
    for (const tag of ["div","span"]) inputs.push({kind:"flex",direction:"column",count:2,pre:true,tag,autoBasis:true});
    for (const direction of ["row","row-reverse"]) inputs.push({kind:"flex",direction,count:2,pre:true,leafWidth:35,parentWidth:60});
    inputs.push({kind:"flex",direction:"row",count:2,pre:true,preserveOwner:true,unsupported:true});
    inputs.push({kind:"flex",direction:"column",count:2,pre:false,nonSpace:true,unsupported:true});
    inputs.push({kind:"grid",direction:"row",count:2,pre:false,nonSpace:true,unsupported:true});
    const cases=[];
    for(const input of inputs) {
        const {kind,direction,count,pre,preserveOwner,nonSpace,tag="div",autoBasis,leafWidth,parentWidth}=input;
        const column=direction==="column";
        const items=Array.from({length:count},(_,i)=>`<div id="${i===count-1?'p':`s${i}`}" style="width:${column?80:40}px;height:${column?40:80}px;white-space:${preserveOwner?'pre':'normal'};${autoBasis?'flex-basis:0px;flex-grow:1;':''}${i===count-1?'transform:translate(1px,2px)':''}">${i===count-1?`\n  <${tag} id=f style="position:fixed;left:50%;top:50%;width:25%;height:50%">\n </${tag}>\n `:leafWidth?`\n <div id=l${i} style="width:${leafWidth}px;height:20px">\n </div>\n `:''}</div>`).join(nonSpace?'\u00a0':'\n\t ');
        const parent=kind==="flex" ? `display:flex;flex-direction:${direction};width:${column?80:(parentWidth??count*24)}px;height:${autoBasis?'auto':`${column?count*24:80}px`}` : `display:grid;width:${count*40}px;grid-template-columns:${Array(count).fill('40px').join(' ')}`;
        const html=`<!doctype html><body style="margin:0;height:1000px">\n <div style="position:absolute;left:40px;top:30px">\n <div style="${parent};white-space:${pre?'pre':'normal'}">\n ${items}\n </div>\n </div>\n </body>`;
        await page.setContent(html);
        await page.evaluate(()=>scrollTo(0,0));
        const sample=()=>{const rects=["p","f"].map(id=>{const r=document.getElementById(id).getBoundingClientRect();return [r.x,r.y,r.width,r.height];});const r=document.getElementById("f").getBoundingClientRect();return {rects,hit:document.elementFromPoint(r.x+r.width/2,r.y+r.height/2)?.id||""};};
        const initial=await page.evaluate(sample);
        await page.evaluate(()=>scrollTo(0,20));
        const scrolled=await page.evaluate(sample);
        cases.push({...input,html,initial,scrolled});
    }
    writeFileSync(values.out,JSON.stringify({browser:browser.version(),executableSha256,probeSha256:hash(readFileSync(new URL(import.meta.url))),cases},null,2)+"\n",{flag:"wx"});
} finally { await browser.close(); }
