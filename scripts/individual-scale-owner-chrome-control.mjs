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
  await page.setContent(`<style>body{margin:0;height:1000px}#w{position:absolute;left:40px;top:30px;width:100px;height:80px}#p{width:100px;height:80px;overflow:hidden;translate:0px;rotate:0deg;scale:-1.5 0.5}#fill{height:200px}#f,#a{top:27px;width:20px;height:10px}#f{position:fixed;left:90px}#a{position:absolute;left:5px}#z{position:fixed;left:0;top:250px;width:5px;height:10px}</style><div id=w><div id=p><div id=fill></div><div id=f></div><div id=a></div><div id=z></div></div></div>`);
  await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
  const result = await page.evaluate(() => {
    const read = () => ["#p", "#f", "#a"].map((s) => {
      const r = document.querySelector(s).getBoundingClientRect();
      return [r.x, r.y, r.width, r.height];
    });
    const initial = read();
    const scrollExtent = [document.querySelector("#p").scrollWidth, document.querySelector("#p").scrollHeight];
    const initialHits = [[20, 65], [5, 65]].map(([x, y]) => document.elementFromPoint(x, y)?.id ?? "");
    scrollTo(0, 20);
    document.querySelector("#p").scrollTop = 10;
    return { initial, scrollExtent, initialHits, scrolled: read(),
      scrolledHits: [[20, 40], [5, 40]].map(([x, y]) => document.elementFromPoint(x, y)?.id ?? ""),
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
    const initialHits = [[25, 72], [10, 72]].map(([x, y]) => document.elementFromPoint(x, y)?.id ?? "");
    scrollTo(0, 20);
    document.querySelector("#p").scrollTop = 10;
    return { initial, scrollExtent, initialHits, scrolled: read(),
      scrolledHits: [[25, 47], [10, 47]].map(([x, y]) => document.elementFromPoint(x, y)?.id ?? "") };
  });
  await page.setContent(`<style>body{margin:0}#p{display:block;width:100px;height:80px;translate:0px;rotate:0deg;scale:-1.5 0.5}#f{position:fixed;left:5px;top:7px;width:20px;height:10px;z-index:10}#overlay{position:absolute;left:127.5px;top:53.5px;width:30px;height:5px;z-index:1}</style><div id=p><div id=f></div></div><div id=overlay></div>`);
  result.stacking = await page.evaluate(() => document.elementFromPoint(135,55)?.id ?? "");
  result.referenceCases = [];
  for (const style of ["width:0px;height:80px;scale:0.125 8", "width:100px;height:0px;scale:-8 -0.125", "width:10.015625px;height:9.984375px;scale:-0.125 8", "width:10.01px;height:9.99px;scale:2", "width:100px;height:80px;scale:0 1"]) {
    await page.setContent(`<style>body{margin:0}#p{display:block;${style}}#f{position:fixed;left:5px;top:7px;width:20px;height:10px}</style><div id=p><div id=f></div></div>`);
    const rect = await page.evaluate(() => {const r=document.querySelector('#f').getBoundingClientRect();return [r.x,r.y,r.width,r.height]});
    result.referenceCases.push({style,rect});
  }
  result.browser = await browser.version();
  result.probeSha256 = createHash("sha256").update(readFileSync(fileURLToPath(import.meta.url))).digest("hex");
  writeFileSync(arg("--out"), `${JSON.stringify(result, null, 2)}\n`, { flag: "wx" });
} finally { await browser.close(); }
