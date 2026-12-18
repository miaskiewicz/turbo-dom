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
	for (const {tracks, rows, columnGap, rowGap, allOwners=false} of [
        {tracks:[40,40,40], rows:[80], columnGap:0, rowGap:0},
        {tracks:[30,40,50], rows:[80], columnGap:0, rowGap:0},
        {tracks:[20,30,40,50], rows:[80], columnGap:0, rowGap:0},
        {tracks:[10,20,30,40,50,10,20,30], rows:[80], columnGap:0, rowGap:0},
        {tracks:[40,60], rows:[30,50], columnGap:0, rowGap:0},
        {tracks:[40,60], rows:[30,50], columnGap:3, rowGap:5, allOwners:true},
        {tracks:[30,40,50], rows:[20,40], columnGap:5, rowGap:7},
        {tracks:[30,40], rows:[20,30,40], columnGap:0.5, rowGap:1.25},
    ])
		for (let ownerIndex=0;ownerIndex<tracks.length*rows.length;ownerIndex++)
			for (const left of ["5px", "-15px"]) {
				const width = tracks.reduce((a, b) => a + b, 0) + columnGap*(tracks.length-1),
					items = Array.from({length:tracks.length*rows.length},(_,i)=>tracks[i%tracks.length])
						.map(
							(w, i) =>
								`<div id="${i === ownerIndex ? "p" : `s${i}`}" style="width:${w}px;height:${rows[Math.floor(i/tracks.length)]}px;${(i === ownerIndex || allOwners) ? "overflow:hidden;transform:translate(1px,0)" : ""}">${(i === ownerIndex || allOwners) ? '<div id="' + (i===ownerIndex ? 'f' : `f${i}`) + '" style="position:fixed;left:' + left + ';top:7px;width:20px;height:10px"></div>' : ""}</div>`,
						)
						.join("");
				await page.setContent(
					`<style>body{margin:0;height:1000px}#w{position:absolute;left:40px;top:30px}#g{display:grid;width:${width}px;grid-template-columns:${tracks.map((v) => `${v}px`).join(" ")};${rows.length>1 ? `grid-template-rows:${rows.map(v=>`${v}px`).join(" ")};column-gap:${columnGap}px;row-gap:${rowGap}px` : ""}}</style><body id=u><div id=w><div id=g>${items}</div></div></body>`,
				);
				await page.evaluate(() => scrollTo(0, 0));
				const result = await page.evaluate(() => {
					const read = () =>
						["g", "p", "f", "u"].map((id) => {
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
				cases.push({ tracks, rows, columnGap, rowGap, allOwners, ownerIndex, left, ...result });
			}
	writeFileSync(
		values.out,
		`${JSON.stringify({ browser: `Chrome/${version}`, executableSha256: executable, probeSha256: hash(readFileSync(new URL(import.meta.url))), cases }, null, 2)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
