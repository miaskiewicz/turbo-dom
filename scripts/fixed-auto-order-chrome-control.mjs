import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";
const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out) throw new Error("Pass --chrome and --out");
const hash = (data) => createHash("sha256").update(data).digest("hex");
const executable = hash(readFileSync(values.chrome));
if (
	executable !==
	"61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
)
	throw new Error("Chrome pin mismatch");
const { chromium } = createRequire(import.meta.url)(
	process.env.PLAYWRIGHT_CORE,
);
const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
});
try {
	const version = browser.version();
	if (version !== "158.0.8127.88") throw new Error("Chrome version mismatch");
	const page = await browser.newPage({
		viewport: { width: 240, height: 200 },
		deviceScaleFactor: 1,
	});
	const cases = [];
	for (const fixedIndex of [0, 1, 2])
		for (const top of ["50%", "auto"])
			for (const overflow of ["visible", "hidden"]) {
				const flows = [
					"<div id=a style='height:30px'></div>",
					"<div id=b style='height:50px'></div>",
				];
				flows.splice(
					fixedIndex,
					0,
					`<div id=f style="position:fixed;left:5px;top:${top};width:20px;height:50%"></div>`,
				);
				await page.setContent(
					`<style>body{margin:0;height:1000px}#p{position:absolute;left:40px;top:30px;width:100px;overflow:${overflow};transform:translate(1px,2px)}</style><body id=u><div id=p>${flows.join("")}</div></body>`,
				);
				await page.evaluate(() => scrollTo(0, 0));
				const result = await page.evaluate(() => {
					const read = () =>
						["p", "a", "b", "f", "u"].map((id) => {
							const r = document.getElementById(id).getBoundingClientRect();
							return [r.x, r.y, r.width, r.height];
						});
					const initial = read();
					const r = document.getElementById("f").getBoundingClientRect();
					const hit =
						document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)
							?.id || "";
					scrollTo(0, 20);
					return { initial, scrolled: read(), hit };
				});
				cases.push({ fixedIndex, top, overflow, ...result });
			}

	writeFileSync(
		values.out,
		`${JSON.stringify({ browser: `Chrome/${version}`, executableSha256: executable, probeSha256: hash(readFileSync(new URL(import.meta.url))), cases }, null, 2)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
