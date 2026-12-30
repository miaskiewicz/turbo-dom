import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

const args = process.argv.slice(2);
const arg = (name) => args[args.indexOf(name) + 1];
if (
	!args.includes("--chrome") ||
	!args.includes("--out") ||
	!process.env.PLAYWRIGHT_CORE
) {
	throw new Error("Pass --chrome PATH, --out PATH, and PLAYWRIGHT_CORE");
}
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_CORE);

// Sixteen Chrome-158 cases for the CSS 2D Individual Transform Properties
// (`translate`, `rotate`, `scale`) in CSS Transforms 2 §4.1 order. The owner
// is `position:absolute; left:0; top:0; transform-origin:0 0` so the owner's
// box lives in a pristine (0,0,w,h) frame and the composed matrix maps
// corners to the recorded bounding client rect without an extra viewport or
// origin offset. Combinations cover each property alone, every pair, all
// three together, and the "individual + plain `transform:`" interleaving
// where the spec composes the individual chain BEFORE `transform:`.
const cases = [
	{
		id: "translate-two-lengths",
		owner: "translate:10px 20px",
		width: 100,
		height: 80,
	},
	{
		id: "translate-one-length",
		owner: "translate:15px",
		width: 50,
		height: 40,
	},
	{
		id: "translate-negative",
		owner: "translate:-5px -7px",
		width: 60,
		height: 40,
	},
	{
		id: "rotate-ninety-degrees",
		owner: "rotate:90deg",
		width: 100,
		height: 80,
	},
	{
		id: "rotate-negative-forty-five",
		owner: "rotate:-45deg",
		width: 60,
		height: 60,
	},
	{
		id: "rotate-one-eighty",
		owner: "rotate:180deg",
		width: 80,
		height: 50,
	},
	{
		id: "scale-uniform",
		owner: "scale:2",
		width: 50,
		height: 40,
	},
	{
		id: "scale-non-uniform",
		owner: "scale:2 3",
		width: 40,
		height: 30,
	},
	{
		id: "scale-fractional",
		owner: "scale:0.5 0.25",
		width: 100,
		height: 80,
	},
	{
		id: "translate-rotate-pair",
		owner: "translate:10px 20px;rotate:45deg",
		width: 100,
		height: 80,
	},
	{
		id: "translate-scale-pair",
		owner: "translate:10px 20px;scale:2 3",
		width: 50,
		height: 40,
	},
	{
		id: "rotate-scale-pair",
		owner: "rotate:45deg;scale:2 1.5",
		width: 60,
		height: 40,
	},
	{
		id: "translate-rotate-scale-all-three",
		owner: "translate:10px 20px;rotate:30deg;scale:2 3",
		width: 40,
		height: 30,
	},
	{
		id: "individual-composes-before-transform",
		owner:
			"translate:5px 10px;rotate:15deg;scale:2 1;transform:translate(3px,7px)",
		width: 60,
		height: 60,
		// For the module's pure matrix output we test the INDIVIDUAL chain
		// alone; the integration test applies the recorded `transform:` offset
		// on top to match Chrome's rect.
		trailingTransform: [3.0, 7.0],
	},
	{
		id: "rotate-z-keyword-two-token",
		owner: "rotate:z 60deg",
		width: 80,
		height: 60,
	},
	{
		id: "rotate-axis-triplet-positive-z",
		owner: "rotate:0 0 1 30deg",
		width: 50,
		height: 50,
	},
];

const launchArgs = ["--use-mock-keychain", "--password-store=basic"];
const browser = await chromium.launch({
	executablePath: arg("--chrome"),
	headless: true,
	args: launchArgs,
});
try {
	const page = await browser.newPage({
		viewport: { width: 400, height: 400 },
		deviceScaleFactor: 1,
	});
	const captured = [];
	for (const entry of cases) {
		await page.setContent(
			`<style>body{margin:0}#p{position:absolute;left:0;top:0;width:${entry.width}px;height:${entry.height}px;transform-origin:0 0;${entry.owner}}</style><div id=p></div>`,
		);
		const rect = await page.evaluate(() => {
			const r = document.querySelector("#p").getBoundingClientRect();
			return [r.x, r.y, r.width, r.height];
		});
		captured.push({
			id: entry.id,
			owner: entry.owner,
			width: entry.width,
			height: entry.height,
			...(entry.trailingTransform
				? { trailingTransform: entry.trailingTransform }
				: {}),
			rect,
		});
	}
	const probeSha256 = createHash("sha256")
		.update(readFileSync(fileURLToPath(import.meta.url)))
		.digest("hex");
	const result = {
		browser: await browser.version(),
		platform: process.platform,
		architecture: process.arch,
		viewport: [400, 400],
		deviceScaleFactor: 1,
		launchArgs,
		probeSha256,
		cases: captured,
	};
	writeFileSync(arg("--out"), `${JSON.stringify(result, null, 2)}\n`, {
		flag: "wx",
	});
} finally {
	await browser.close();
}
