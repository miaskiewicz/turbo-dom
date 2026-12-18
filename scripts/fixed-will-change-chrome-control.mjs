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
  await page.setContent(`<style>body{margin:0;height:1000px}#w{position:absolute;left:40px;top:30px}#p{width:100px;height:80px;overflow:hidden;will-change:transform;transform:translate(10px,20px)}#fill{height:200px}#f,#a{top:27px;width:20px;height:10px}#f{position:fixed;left:90px}#a{position:absolute;left:5px}</style><div id=w><div id=p><div id=fill></div><div id=f></div><div id=a></div></div></div>`);
  const result = await page.evaluate(() => {
    const read = () => ["#p", "#f", "#a"].map((s) => {
      const r = document.querySelector(s).getBoundingClientRect();
      return [r.x, r.y, r.width, r.height];
    });
    const initial = read();
    const initialHits = [[145, 82], [155, 82]].map(([x, y]) => document.elementFromPoint(x, y)?.id ?? "");
    scrollTo(0, 20);
    document.querySelector("#p").scrollTop = 10;
    return { initial, initialHits, scrolled: read(),
      scrolledHits: [[145, 52], [155, 52]].map(([x, y]) => document.elementFromPoint(x, y)?.id ?? ""),
      scroll: [scrollY, document.querySelector("#p").scrollTop] };
  });
  result.browser = await browser.version();
  result.probeSha256 = createHash("sha256").update(readFileSync(fileURLToPath(import.meta.url))).digest("hex");
  writeFileSync(arg("--out"), `${JSON.stringify(result, null, 2)}\n`, { flag: "wx" });
} finally { await browser.close(); }
