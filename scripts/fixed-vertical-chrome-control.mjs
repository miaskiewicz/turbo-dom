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
		viewport: { width: 200, height: 200 },
		deviceScaleFactor: 1,
	});
	const cases = [];
	for (const display of ["block", "inline"])
		for (const mode of ["vertical-rl", "vertical-lr"])
			for (const direction of ["ltr", "rtl"])
				for (const inset of [
					"left:5px;top:7px",
					"left:-15px;top:7px",
					"inset-inline-start:7px;inset-block-start:5px",
					"left:25%;top:25%",
					"inset-inline-end:25%;inset-block-end:25%",
				])
					for (const transform of [
						"translate(10px,20px)",
						"scale(1.5)",
						"scale(1.25)",
						"rotate(15deg)",
						"matrix(1,0.2,-0.1,1,10,20)",
						"translate(10px,20px) rotate(15deg)",
					]) {
						await page.setContent(
							`<!doctype html><style>body{margin:0;font:16px/18px Arial}#p{display:${display};position:absolute;left:40px;top:30px;width:100px;height:80px;writing-mode:${mode};direction:${direction};transform:${transform};transform-origin:0 0;overflow:hidden}#c{position:fixed;${inset};width:20px;height:10px}</style><div id=p><div id=c></div></div><div id=unrelated>text</div>`,
						);
						const result = await page.evaluate(() => {
							const p = document.querySelector("#p"),
								c = document.querySelector("#c"),
								u = document.querySelector("#unrelated");
							const rect = (e) => {
								const r = e.getBoundingClientRect();
								return [r.x, r.y, r.width, r.height];
							};
							const r = c.getBoundingClientRect();
							return {
								parent: rect(p),
								child: rect(c),
								unrelated: rect(u),
								hit:
									document.elementFromPoint(
										r.x + r.width / 2,
										r.y + r.height / 2,
									)?.id || null,
							};
						});
						cases.push({
							display,
							mode,
							direction,
							inset,
							transform,
							...result,
						});
					}
	writeFileSync(
		values.out,
		`${JSON.stringify({ browser: `Chrome/${version}`, executableSha256: executable, probeSha256: hash(readFileSync(new URL(import.meta.url))), cases }, null, 2)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
