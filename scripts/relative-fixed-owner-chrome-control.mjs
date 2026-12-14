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
  await page.setContent(`<style>body{margin:0;height:1000px}#w{position:absolute;left:40px;top:30px;width:100px;height:80px}#p{width:100px;height:80px;overflow:hidden;will-change:transform;position:relative;left:10px;right:99px;top:15px;bottom:99px}#fill{height:200px}#f,#a{top:27px;width:20px;height:10px}#f{position:fixed;left:90px}#a{position:absolute;left:5px}#z{position:fixed;left:0;top:250px;width:5px;height:10px}#after{width:20px;height:10px}</style><div id=w><div id=p><div id=fill></div><div id=f></div><div id=a></div><div id=z></div></div><div id=after></div></div>`);
  await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
  const result = await page.evaluate(() => {
    const read = () => ["#p", "#f", "#a"].map((s) => {
      const r = document.querySelector(s).getBoundingClientRect();
      return [r.x, r.y, r.width, r.height];
    });
    const initial = read();
    const ar = document.querySelector("#after").getBoundingClientRect();
    const flow = [ar.x, ar.y, ar.width, ar.height];
    const scrollExtent = [document.querySelector("#p").scrollWidth, document.querySelector("#p").scrollHeight];
    const initialHits = [[145, 77], [155, 77]].map(([x, y]) => document.elementFromPoint(x, y)?.id ?? "");
    scrollTo(0, 20);
    document.querySelector("#p").scrollTop = 10;
    return { initial, flow, scrollExtent, initialHits, scrolled: read(),
      scrolledHits: [[145, 47], [155, 47]].map(([x, y]) => document.elementFromPoint(x, y)?.id ?? ""),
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
    const initialHits = [[150, 84], [160, 84]].map(([x, y]) => document.elementFromPoint(x, y)?.id ?? "");
    scrollTo(0, 20);
    document.querySelector("#p").scrollTop = 10;
    return { initial, scrollExtent, initialHits, scrolled: read(),
      scrolledHits: [[150, 54], [160, 54]].map(([x, y]) => document.elementFromPoint(x, y)?.id ?? "") };
  });
  result.relativeCases = [];
  for (const owner of ["will-change:transform;position:relative;right:10px;bottom:15px", "translate:10px -5px;position:relative;left:10px;top:15px", "scale:-1.5 0.5;position:relative;left:10px;top:15px", "rotate:90deg;position:relative;left:10px;top:15px", "will-change:transform;position:relative;left:10.01px;top:-2.01px", "will-change:transform;position:relative;left:10.015625px;top:-2.015625px", "will-change:transform;position:relative;left:1000000px;top:-1000000px"]) {
    await page.evaluate(() => scrollTo(0,0));
    await page.setContent(`<style>body{margin:0}#w{position:absolute;left:40px;top:30px}#p{display:block;width:100px;height:80px;${owner}}#f{position:fixed;left:5px;top:7px;width:20px;height:10px}</style><div id=w><div id=p><div id=f></div></div></div>`);
    const rect=await page.evaluate(() => {const r=document.querySelector('#f').getBoundingClientRect();return [r.x,r.y,r.width,r.height]});
    result.relativeCases.push({owner,rect});
  }
  result.browser = await browser.version();
  result.probeSha256 = createHash("sha256").update(readFileSync(fileURLToPath(import.meta.url))).digest("hex");
  writeFileSync(arg("--out"), `${JSON.stringify(result, null, 2)}\n`, { flag: "wx" });
} finally { await browser.close(); }
