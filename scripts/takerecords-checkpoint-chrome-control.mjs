import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";
const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out) throw Error("Pass --chrome and --out");
const hash = (bytes) => createHash("sha256").update(bytes).digest("hex");
const executable = hash(readFileSync(values.chrome));
if (
	executable !==
	"61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
)
	throw Error("Chrome pin mismatch");
const require = createRequire(import.meta.url),
	{ chromium } = require(process.env.PLAYWRIGHT_CORE);
const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
});
try {
	const version = browser.version();
	if (version !== "158.0.8127.88") throw Error("Chrome version mismatch");
	const page = await browser.newPage();
	const html = `<!doctype html><script>globalThis.order=[];Promise.resolve().then(()=>{order.push('outer');queueMicrotask(()=>order.push('inner'))});setTimeout(()=>order.push('timer'),0)</script><script>order.push('second-script')</script>`;
	await page.goto("data:text/html," + encodeURIComponent(html));
	await page.waitForFunction(() => order.includes("timer"));
	const result = await page.evaluate(() => order);
	writeFileSync(
		values.out,
		JSON.stringify(
			{
				browser: `Chrome/${version}`,
				executableSha256: executable,
				collectorSha256: hash(readFileSync(new URL(import.meta.url))),
				result,
			},
			null,
			2,
		) + "\n",
	);
} finally {
	await browser.close();
}
