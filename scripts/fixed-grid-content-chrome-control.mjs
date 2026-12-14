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
	for (const tracks of [
		[50, 50],
		[40, 60],
		[64, 32],
	])
		for (const ownerIndex of [0, 1])
			for (const left of ["5px", "-15px"])
				for (const leafHeight of [20, 100]) {
					const width = tracks[0] + tracks[1],
						items = tracks
							.map(
								(w, i) =>
									`<div id="${i === ownerIndex ? "p" : "s"}" style="width:${w}px;height:80px;${i === ownerIndex ? "overflow:hidden;transform:translate(1px,0)" : ""}">${i === ownerIndex ? '<div id="f" style="position:fixed;left:' + left + ';top:7px;width:20px;height:10px"></div>' : `<div id=l style="width:20px;height:${leafHeight}px"></div>`}</div>`,
							)
							.join("");
					await page.setContent(
						`<style>body{margin:0;height:1000px}#w{position:absolute;left:40px;top:30px}#g{display:grid;width:${width}px;grid-template-columns:${tracks[0]}px ${tracks[1]}px}</style><body id=u><div id=w><div id=g>${items}</div></div></body>`,
					);
					await page.evaluate(() => scrollTo(0, 0));
					const result = await page.evaluate(() => {
						const read = () =>
							["g", "p", "s", "l", "f", "u"].map((id) => {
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
					cases.push({ tracks, ownerIndex, left, leafHeight, ...result });
				}
	writeFileSync(
		values.out,
		`${JSON.stringify({ browser: `Chrome/${version}`, executableSha256: executable, probeSha256: hash(readFileSync(new URL(import.meta.url))), cases }, null, 2)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
