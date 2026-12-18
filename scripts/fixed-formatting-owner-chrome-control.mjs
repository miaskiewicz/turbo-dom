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
    const cases = [];
    for (const ancestor of [false,true,"auto"])
    for (const height of ["80px", "auto"])
    for (const frame of ["", "padding:10px;border:2px solid black"])
    for (const display of ["flex","inline-flex","grid","inline-grid"])
        for (const direction of (display.includes("flex") ? ["row","row-reverse","column","column-reverse"] : ["row"]))
            for (const fixed of [
                "left:50%;top:50%;width:20%;height:50%",
                "right:5px;bottom:7px;width:20px;height:10px",
                "left:5px;top:7px;width:20px;height:10px",
                "width:20px;height:10px",
            ]) {
                if (ancestor === "auto" && display.startsWith("inline-")) continue;
                const owner = `display:${display};width:100px;height:${height};${frame};transform:translate(1px,2px);flex-direction:${direction};align-items:center;justify-content:center;${display.includes("grid") ? "grid-template-columns:40px 40px;grid-template-rows:30px" : ""}`;
                const outerStart = ancestor ? `<div style="position:absolute;left:10px;top:15px;width:180px;height:${ancestor === "auto" ? "auto" : "160px"};transform:translate(3px,4px)">` : "";
                const outerEnd = ancestor ? "</div>" : "";
                const html = `<!doctype html><body style="margin:0;height:1000px">${outerStart}<div id=p style="position:${ancestor === "auto" ? "relative" : "absolute"};left:40px;top:30px;${owner}"><div style="width:40px;height:30px"></div><div style="width:40px;height:30px"></div><div id=f style="position:fixed;${fixed}"></div></div>${outerEnd}</body>`;
                await page.setContent(html);
                await page.evaluate(()=>scrollTo(0,0));
                const sample = () => {
                    const rects = ["p","f"].map(id=>{const r=document.getElementById(id).getBoundingClientRect();return [r.x,r.y,r.width,r.height];});
                    const r=document.getElementById("f").getBoundingClientRect();
                    return {rects,hit:document.elementFromPoint(r.x+r.width/2,r.y+r.height/2)?.id||""};
                };
                const initial = await page.evaluate(sample);
                await page.evaluate(()=>scrollTo(0,20));
                const scrolled = await page.evaluate(sample);
                cases.push({display,direction,fixed,frame,height,ancestor,html,initial,scrolled});
            }
    writeFileSync(values.out,JSON.stringify({browser:browser.version(),executableSha256,probeSha256:hash(readFileSync(new URL(import.meta.url))),cases},null,2)+"\n",{flag:"wx"});
} finally { await browser.close(); }
