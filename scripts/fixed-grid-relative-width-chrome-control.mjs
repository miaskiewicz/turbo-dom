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
    for (const config of [{tracks:[80],rows:[80]},{tracks:[80],rows:[80],explicitRows:true},{tracks:[40,60],rows:[80]},{tracks:[20,30,40,50],rows:[80]},{tracks:[40,60],rows:[30,50]}])
        for (const width of ["unset","auto","50%","100%","125%","track"])
            for (const tag of ["div","span"])
                for(let owner=0;owner<config.tracks.length*config.rows.length;owner++) for (const heightMode of ["fixed","auto","percent","auto-owner"]) inputs.push({...config,width,tag,owner,heightMode});
    for (const width of ["auto","50%"]) for (const tag of ["div","span"]) for(let owner=0;owner<4;owner++) for (const heightMode of ["fixed","auto","percent","auto-owner"]) inputs.push({tracks:[40,60],rows:[30,50],width,tag,owner,allOwners:true,heightMode});
    for (const owner of [0,1]) inputs.push({tracks:[40,60],rows:[80],itemHeights:[70,80.5],width:"auto",tag:"div",owner,heightMode:"fixed"});
    inputs.push({tracks:[80],rows:[80],width:"33.333%",owner:0,tag:"div",unsupported:true});
    inputs.push({tracks:[80],rows:[80],width:"auto",owner:0,tag:"div",fixed:"left:33.333%;top:50%;width:25%;height:50%",unsupported:true});
    inputs.push({tracks:[80],rows:[80],width:"auto",owner:0,tag:"div",extra:"justify-self:center",unsupported:true});
    const cases=[];
    for(const input of inputs) {
        const {tracks,rows,width,tag,owner,allOwners,extra,explicitRows,itemHeights,heightMode="fixed"}=input;
        const gap=rows.length>1 ? 3 : 0;
        const fixed=input.fixed||"left:50%;top:50%;width:25%;height:50%";
        const items=Array.from({length:tracks.length*rows.length},(_,i)=>`<div id="${i===owner?'p':`s${i}`}" style="${width==='unset'?'':`width:${width==='track'?`${tracks[i%tracks.length]}px`:width};`}height:${heightMode==='auto'||(heightMode==='auto-owner'&&i===owner)?'auto':heightMode==='percent'&&i===owner?'50%':`${itemHeights?.[i]??rows[Math.floor(i/tracks.length)]}px`};${(i===owner||allOwners)?`transform:translate(1px,2px);${extra||''}`:''}">${(i===owner||allOwners)?`\n <${tag} id="${i===owner?'f':`f${i}`}" style="position:fixed;${fixed}"></${tag}>\n `:''}</div>`).join('\n ');
        const html=`<!doctype html><body style="margin:0;height:1000px">\n <div style="position:absolute;left:40px;top:30px">\n <div style="display:grid;width:${tracks.reduce((a,b)=>a+b,0)+gap*(tracks.length-1)}px;grid-template-columns:${tracks.map(w=>`${w}px`).join(' ')};${rows.length>1||explicitRows?`grid-template-rows:${rows.map(h=>`${h}px`).join(' ')};column-gap:${gap}px;row-gap:5px`:''}">\n ${items}\n </div>\n </div>\n </body>`;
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
