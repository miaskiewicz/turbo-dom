import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

const args = process.argv.slice(2);
const arg = (name) => args[args.indexOf(name) + 1];
if (!args.includes("--chrome") || !args.includes("--out") || !process.env.PLAYWRIGHT_CORE) throw new Error("Pass --chrome PATH, --out PATH, and PLAYWRIGHT_CORE");
const { chromium } = createRequire(import.meta.url)(process.env.PLAYWRIGHT_CORE);
const browser = await chromium.launch({ executablePath: arg("--chrome"), headless: true, args: ["--use-mock-keychain", "--password-store=basic"] });
try {
  if ((await browser.version()) !== "158.0.8127.88") throw new Error("Unexpected Chrome version");
  const page = await browser.newPage({ viewport: { width: 200, height: 200 }, deviceScaleFactor: 1 });
  await page.setContent(`<style>body{margin:0;height:1000px}#w{position:absolute;left:40px;top:30px}#g{display:grid;width:50px;grid-template-columns:50px}#p{width:100px;height:80px;overflow:hidden;transform:translate(1px,0)}#f{position:fixed;left:75%;top:75%;width:30%;height:50%}#a{position:absolute;left:5px;top:7px;width:20px;height:10px}</style><div id=w><div id=g><div id=p><div id=f></div><div id=a></div></div></div></div>`);
  await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
  const result = await page.evaluate(() => {
    const read = () => ["#g", "#p", "#f", "#a"].map((s) => { const r = document.querySelector(s).getBoundingClientRect(); return [r.x, r.y, r.width, r.height]; });
    const initial = read();
    const extent = [p.scrollWidth, p.scrollHeight];
    const hits = [[120, 95], [145, 95]].map(([x, y]) => document.elementFromPoint(x, y)?.id ?? "");
    scrollTo(0,20); p.scrollTop=10;
    return { initial, extent, hits, scrolled:read(), scrolledHits:[[120,65],[145,65]].map(([x,y])=>document.elementFromPoint(x,y)?.id ?? ""), scroll:[scrollY,p.scrollTop] };
  });
  result.browser = await browser.version();
  result.probeSha256 = createHash("sha256").update(readFileSync(fileURLToPath(import.meta.url))).digest("hex");
  writeFileSync(arg("--out"), `${JSON.stringify(result, null, 2)}\n`, { flag: "wx" });
} finally { await browser.close(); }
