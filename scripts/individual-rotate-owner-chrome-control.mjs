import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

const args = process.argv.slice(2);
const arg = (name) => args[args.indexOf(name) + 1];
if (!args.includes("--chrome") || !args.includes("--out") || !process.env.PLAYWRIGHT_CORE) {
  throw new Error("Pass --chrome PATH, --out PATH, and PLAYWRIGHT_CORE");
}
const { chromium } = createRequire(import.meta.url)(process.env.PLAYWRIGHT_CORE);
const browser = await chromium.launch({
  executablePath: arg("--chrome"), headless: true,
  args: ["--use-mock-keychain", "--password-store=basic"],
});
try {
  if ((await browser.version()) !== "158.0.8127.88") throw new Error("Unexpected Chrome version");
  const page = await browser.newPage({ viewport: { width: 200, height: 200 }, deviceScaleFactor: 1 });
  await page.setContent(`<style>body{margin:0;height:1000px}#w{position:absolute;left:40px;top:30px;width:100px;height:80px}#p{width:100px;height:80px;overflow:hidden;translate:0px;rotate:90deg;scale:1}#fill{height:200px}#f,#a{top:27px;width:20px;height:10px}#f{position:fixed;left:90px}#a{position:absolute;left:5px}#z{position:fixed;left:0;top:250px;width:5px;height:10px}</style><div id=w><div id=p><div id=fill></div><div id=f></div><div id=a></div><div id=z></div></div></div>`);
  await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
  const result = await page.evaluate(() => {
    const read = () => ["#p", "#f", "#a"].map((s) => {
      const r = document.querySelector(s).getBoundingClientRect();
      return [r.x, r.y, r.width, r.height];
    });
    const initial = read();
    const scrollExtent = [document.querySelector("#p").scrollWidth, document.querySelector("#p").scrollHeight];
    const initialHits = [[98, 115], [98, 125]].map(([x, y]) => document.elementFromPoint(x, y)?.id ?? "");
    scrollTo(0, 20);
    document.querySelector("#p").scrollTop = 10;
    return { initial, scrollExtent, initialHits, scrolled: read(),
      scrolledHits: [[108, 95], [108, 105]].map(([x, y]) => document.elementFromPoint(x, y)?.id ?? ""),
      scroll: [scrollY, document.querySelector("#p").scrollTop] };
  });
  await page.evaluate(() => {
    scrollTo(0, 0);
    document.querySelector("#p").scrollTop = 0;
    document.querySelector("#w").style.transform = "translate(5px,7px)";
  });
  await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
  result.nested = await page.evaluate(() => {
    const read = () => ["#w", "#p", "#f", "#a"].map((s) => {
      const r = document.querySelector(s).getBoundingClientRect();
      return [r.x, r.y, r.width, r.height];
    });
    const initial = read();
    const scrollExtent = [document.querySelector("#p").scrollWidth, document.querySelector("#p").scrollHeight];
    const initialHits = [[103, 122], [103, 132]].map(([x, y]) => document.elementFromPoint(x, y)?.id ?? "");
    scrollTo(0, 20);
    document.querySelector("#p").scrollTop = 10;
    return { initial, scrollExtent, initialHits, scrolled: read(),
      scrolledHits: [[113, 102], [113, 112]].map(([x, y]) => document.elementFromPoint(x, y)?.id ?? "") };
  });
  await page.setContent(`<style>body{margin:0}#p{display:block;width:100px;height:80px;translate:0px;rotate:90deg;scale:1}#f{position:fixed;left:5px;top:7px;width:20px;height:10px;z-index:10}#overlay{position:absolute;left:93px;top:25px;width:10px;height:20px;z-index:1}</style><div id=p><div id=f></div></div><div id=overlay></div>`);
  result.stacking = await page.evaluate(() => document.elementFromPoint(98,30)?.id ?? "");
  result.referenceCases = [];
  for (const style of ["width:100px;height:80px;rotate:89.999deg", "width:10.015625px;height:9.984375px;rotate:45.25deg", "width:0px;height:80px;rotate:-90deg", "width:100px;height:0px;rotate:360deg", "width:10.01px;height:9.99px;rotate:30deg", "width:1000000px;height:1000000px;rotate:90deg", "width:1000000px;height:1000000px;rotate:180deg", "width:1000000px;height:1000000px;rotate:270deg", "width:1000000px;height:1000000px;rotate:89.999deg", "width:1000000px;height:1000000px;rotate:45.25deg"]) {
    await page.setContent(`<style>body{margin:0}#p{display:block;${style}}#f{position:fixed;left:5px;top:7px;width:20px;height:10px}</style><div id=p><div id=f></div></div>`);
    const rect = await page.evaluate(() => {const r=document.querySelector('#f').getBoundingClientRect();return [r.x,r.y,r.width,r.height]});
    result.referenceCases.push({style,rect});
  }
  result.largeHitCases = [];
  for (const angle of [90, 180, 270, 89.999, 45.25]) {
    await page.evaluate(() => scrollTo(0,0));
    await page.setContent(`<style>body{margin:0;height:2000000px}#w{position:absolute;left:0;top:0}#p{display:block;width:4096px;height:4096px;overflow:hidden;rotate:${angle}deg}#f{position:fixed;left:5px;top:7px;width:20px;height:10px}</style><div id=w><div id=p><div id=f></div></div></div>`);
    const offset = await page.evaluate(() => {const r=document.querySelector('#f').getBoundingClientRect();const x=Math.round(20-r.x),y=Math.round(30-r.y);Object.assign(document.querySelector('#w').style,{left:`${x}px`,top:`${y}px`});return [x,y]});
    const sample = () => {const r=document.querySelector('#f').getBoundingClientRect();const points=[[r.x+r.width/2,r.y+r.height/2],[r.x+0.00001,r.y+0.00001]];return {rect:[r.x,r.y,r.width,r.height],points,hits:points.map(([x,y])=>document.elementFromPoint(x,y)?.id??'')};};
    const initial=await page.evaluate(sample);
    await page.evaluate(() => scrollTo(0,20));
    const scrolled=await page.evaluate(sample);
    result.largeHitCases.push({angle,offset,initial,scrolled});
  }
  result.cancelledHitCases = [];
  for (const angle of [90, 180, 270]) {
    await page.evaluate(() => scrollTo(0,0));
    await page.setContent(`<style>body{margin:0;height:2000000px}#outer{position:absolute;left:0;top:0}#w{width:4096px;height:4096px;transform:translate(1000000px,1000000px)}#x{width:4096px;height:4096px;transform:translate(-1000000px,-1000000px)}#p{display:block;width:4096px;height:4096px;overflow:hidden;rotate:${angle}deg}#f{position:fixed;left:5px;top:7px;width:20px;height:10px}</style><div id=outer><div id=w><div id=x><div id=p><div id=f></div></div></div></div></div>`);
    const offset = await page.evaluate(() => {const r=document.querySelector('#f').getBoundingClientRect();const x=Math.round(20-r.x),y=Math.round(30-r.y);Object.assign(document.querySelector('#outer').style,{left:`${x}px`,top:`${y}px`});return [x,y]});
    const sample = () => {const r=document.querySelector('#f').getBoundingClientRect();const points=[[r.x+r.width/2,r.y+r.height/2],[r.x+0.00001,r.y+0.00001]];return {rect:[r.x,r.y,r.width,r.height],points,hits:points.map(([x,y])=>document.elementFromPoint(x,y)?.id??'')};};
    const initial=await page.evaluate(sample);
    await page.evaluate(() => scrollTo(0,20));
    const scrolled=await page.evaluate(sample);
    result.cancelledHitCases.push({angle,offset,initial,scrolled});
  }
  result.farHitCases = [];
  for (const angle of [90, 180, 270]) {
    await page.evaluate(() => scrollTo(0,0));
    await page.setContent(`<style>body{margin:0;width:2000000px;height:2000000px}#w{position:absolute;left:1000000px;top:1000000px}#p{display:block;width:4096px;height:4096px;overflow:hidden;rotate:${angle}deg}#f{position:fixed;left:5px;top:7px;width:20px;height:10px}</style><div id=w><div id=p><div id=f></div></div></div>`);
    const offset = await page.evaluate(() => {const r=document.querySelector('#f').getBoundingClientRect();const x=Math.round(r.x-20),y=Math.round(r.y-30);scrollTo(x,y);return [x,y]});
    const sample = () => {const r=document.querySelector('#f').getBoundingClientRect();const points=[[r.x+r.width/2,r.y+r.height/2],[r.x+0.00001,r.y+0.00001]];return {rect:[r.x,r.y,r.width,r.height],points,hits:points.map(([x,y])=>document.elementFromPoint(x,y)?.id??'')};};
    const scrolled=await page.evaluate(sample);
    result.farHitCases.push({angle,offset,scrolled});
  }
  result.browser = await browser.version();
  result.probeSha256 = createHash("sha256").update(readFileSync(fileURLToPath(import.meta.url))).digest("hex");
  writeFileSync(arg("--out"), `${JSON.stringify(result, null, 2)}\n`, { flag: "wx" });
} finally { await browser.close(); }
