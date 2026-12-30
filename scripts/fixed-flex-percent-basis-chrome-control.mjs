import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";

const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out || !process.env.PLAYWRIGHT_CORE)
	throw new Error("Pass --chrome, --out, and PLAYWRIGHT_CORE");
const hash = (data) => createHash("sha256").update(data).digest("hex");
const executableSha256 = hash(readFileSync(values.chrome));
if (
	executableSha256 !==
	"61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
)
	throw new Error("Chrome pin mismatch");
const { chromium } = createRequire(import.meta.url)(
	process.env.PLAYWRIGHT_CORE,
);
const launchArgs = ["--use-mock-keychain", "--password-store=basic"];
const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args: launchArgs,
});
const scenarios = [
	{ width: 100, gap: 20, basis: [25, 50], grow: [0, 0] },
	{ width: 100, gap: 20, basis: [50, 50], grow: [0, 0] },
	{ width: 160, gap: 0, basis: [25, 50], grow: [1, 1] },
	{
		width: 160,
		gap: 0,
		basis: [25, 25],
		grow: [0.25, 0.25],
		justify: "center",
	},
	{ width: 128, gap: 16, basis: [25, 50], grow: [1, 3] },
	{ width: 80, gap: 0, basis: [150, 50], grow: [0, 0] },
	{ width: 128, gap: 0, basis: [12.5, 37.5], grow: [0, 0] },
	{ width: 100, gap: 20, basis: [0, 25], grow: [1, 1] },
];
try {
	const version = browser.version();
	if (version !== "158.0.8127.88") throw new Error("Chrome version mismatch");
	const page = await browser.newPage({
		viewport: { width: 200, height: 200 },
		deviceScaleFactor: 1,
	});
	const cases = [];
	for (const display of ["flex", "inline-flex"])
		for (const direction of ["row", "row-reverse"])
			for (const autoHeight of [false, true])
				for (const scenario of scenarios)
					for (const owner of [0, 1])
						for (const left of ["25%", "-25%"]) {
							const items = scenario.basis
								.map(
									(basis, index) =>
										`<div id="${index === owner ? "p" : "s"}" style="width:40px;height:40px;flex-basis:${basis}%;flex-grow:${scenario.grow[index]};${index === owner ? "overflow:hidden;transform:translate(1px,2px)" : ""}">${index === owner ? `<div id=f style="position:fixed;left:${left};top:25%;width:50%;height:50%"></div>` : ""}</div>`,
								)
								.join("");
							const html = `<!doctype html><body style="margin:0;height:1000px"><div style="position:absolute;left:8px;top:30px"><div id=g style="box-sizing:border-box;display:${display};flex-direction:${direction};width:${scenario.width}px;height:${autoHeight ? "auto" : "40px"};column-gap:${scenario.gap}px;justify-content:${scenario.justify || "flex-start"}">${items}</div></div></body>`;
							await page.setContent(html);
							await page.evaluate(() => scrollTo(0, 0));
							const sample = () => {
								const rects = ["g", "p", "f", "s"].map((id) => {
									const r = document.getElementById(id).getBoundingClientRect();
									return [r.x, r.y, r.width, r.height];
								});
								const r = document.getElementById("f").getBoundingClientRect();
								return {
									rects,
									hit:
										document.elementFromPoint(
											r.x + r.width / 2,
											r.y + r.height / 2,
										)?.id || "",
								};
							};
							const initial = await page.evaluate(sample);
							await page.evaluate(() => scrollTo(0, 20));
							const scrolled = await page.evaluate(sample);
							cases.push({
								display,
								direction,
								autoHeight,
								scenario,
								owner,
								left,
								html,
								initial,
								scrolled,
							});
						}
	// Definite columns still reject percentages on transformed owners. Prove
	// percentage siblings too: their size moves an otherwise admitted owner.
	for (const direction of ["column", "column-reverse"])
		for (const owner of [0, 1])
			for (const basis of [25, 50, 150])
				for (const gap of [0, 20]) {
					const items = [0, 1]
						.map(
							(index) =>
								`<div id="${index === owner ? "p" : "s"}" style="width:40px;height:40px;flex-shrink:0;${index === owner ? "overflow:hidden;transform:translate(1px,2px)" : `flex-basis:${basis}%`}">${index === owner ? '<div id=f style="position:fixed;left:25%;top:25%;width:50%;height:50%"></div>' : ""}</div>`,
						)
						.join("");
					const html = `<!doctype html><body style="margin:0;height:1000px"><div style="position:absolute;left:8px;top:30px"><div id=g style="display:flex;flex-direction:${direction};width:40px;height:100px;row-gap:${gap}px">${items}</div></div></body>`;
					await page.setContent(html);
					await page.evaluate(() => scrollTo(0, 0));
					const sample = () => {
						const rects = ["g", "p", "f", "s"].map((id) => {
							const r = document.getElementById(id).getBoundingClientRect();
							return [r.x, r.y, r.width, r.height];
						});
						const r = document.getElementById("f").getBoundingClientRect();
						return {
							rects,
							hit:
								document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)
									?.id || "",
						};
					};
					const initial = await page.evaluate(sample);
					await page.evaluate(() => scrollTo(0, 20));
					cases.push({
						direction,
						owner,
						basis,
						gap,
						html,
						initial,
						scrolled: await page.evaluate(sample),
					});
				}

	writeFileSync(
		values.out,
		`${JSON.stringify({ browser: version, executableSha256, probeSha256: hash(readFileSync(new URL(import.meta.url))), launchArgs, viewport: [200, 200], deviceScaleFactor: 1, cases }, null, 2)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
