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
  await page.setContent(`<style>body{margin:0;height:1000px}#w{position:absolute;left:40px;top:30px;width:100px;height:80px}#p{width:100px;height:80px;overflow:hidden;translate:10.5% -5.25%;rotate:0deg;scale:1}#fill{height:200px}#f,#a{top:27px;width:20px;height:10px}#f{position:fixed;left:90px}#a{position:absolute;left:5px}#z{position:fixed;left:0;top:250px;width:5px;height:10px}</style><div id=w><div id=p><div id=fill></div><div id=f></div><div id=a></div><div id=z></div></div></div>`);
  await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
  const result = await page.evaluate(() => {
    const read = () => ["#p", "#f", "#a"].map((s) => {
      const r = document.querySelector(s).getBoundingClientRect();
      return [r.x, r.y, r.width, r.height];
    });
    const initial = read();
    const scrollExtent = [document.querySelector("#p").scrollWidth, document.querySelector("#p").scrollHeight];
    const initialHits = [[145, 54], [155, 54]].map(([x, y]) => document.elementFromPoint(x, y)?.id ?? "");
    scrollTo(0, 20);
    document.querySelector("#p").scrollTop = 10;
    return { initial, scrollExtent, initialHits, scrolled: read(),
      scrolledHits: [[145, 24], [155, 24]].map(([x, y]) => document.elementFromPoint(x, y)?.id ?? ""),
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
    const initialHits = [[150, 61], [160, 61]].map(([x, y]) => document.elementFromPoint(x, y)?.id ?? "");
    scrollTo(0, 20);
    document.querySelector("#p").scrollTop = 10;
    return { initial, scrollExtent, initialHits, scrolled: read(),
      scrolledHits: [[150, 31], [160, 31]].map(([x, y]) => document.elementFromPoint(x, y)?.id ?? "") };
  });
  await page.setContent(`<style>body{margin:0}#p{display:block;width:100px;height:80px;translate:10.5% -5.25%;rotate:0deg;scale:1}#f{position:fixed;left:5px;top:7px;width:20px;height:10px;z-index:10}#overlay{position:absolute;left:5px;top:7px;width:20px;height:10px;z-index:1}</style><div id=p><div id=f></div></div><div id=overlay></div>`);
  result.stacking = await page.evaluate(() => document.elementFromPoint(20,10)?.id ?? "");
  result.referenceCases = [];
  for (const style of ["width:0px;height:80px;translate:70% 10px", "width:100px;height:0px;translate:10px 20%", "width:101.5px;height:81.25px;translate:-2.75% 4.5px;transform-origin:3px 4px", "width:10.01px;height:9.99px;translate:50% -33.333%", "width:10.015625px;height:9.984375px;translate:33.333% -12.5%", "width:0.001px;height:0.001px;translate:0.001% -0.001%", "width:100000px;height:100000px;translate:0.001% -0.001%", "width:1000000000px;height:80px;translate:0.0001% 0"]) {
    await page.setContent(`<style>body{margin:0}#p{display:block;${style}}#f{position:fixed;left:5px;top:7px;width:20px;height:10px}</style><div id=p><div id=f></div></div>`);
    const rect = await page.evaluate(() => {const r=document.querySelector('#f').getBoundingClientRect();return [r.x,r.y,r.width,r.height]});
    result.referenceCases.push({style,rect});
  }
  result.browser = await browser.version();
  result.probeSha256 = createHash("sha256").update(readFileSync(fileURLToPath(import.meta.url))).digest("hex");
  writeFileSync(arg("--out"), `${JSON.stringify(result, null, 2)}\n`, { flag: "wx" });
} finally { await browser.close(); }
