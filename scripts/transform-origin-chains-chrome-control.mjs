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

// `transform-origin: <position> [<position>] [<length>]` on a fixed-containing
// owner block whose 2D transform chain Chrome composes about that origin.
// Every case uses the same owner frame (position:absolute at 40,30, 100x80)
// and the same inner probe (position:fixed at local 5,7, 20x10) so the
// pure function's `T(+o)·M·T(-o)` composition is the only variable.
// Final-row cases cover the depth narrowing: `<length> 0` is admitted
// (planar 3D already landed), but any non-zero Z stays rejected — Chrome's
// rect is recorded for completeness and the parser refuses the input.
const cases = [
	{
		id: "rotate-origin-top-left",
		owner: "transform:rotate(45deg);transform-origin:left top",
	},
	{
		id: "rotate-origin-center-keyword",
		owner: "transform:rotate(45deg);transform-origin:center center",
	},
	{
		id: "rotate-origin-bottom-right",
		owner: "transform:rotate(45deg);transform-origin:right bottom",
	},
	{
		id: "rotate-origin-percentages",
		owner: "transform:rotate(30deg);transform-origin:30% 70%",
	},
	{
		id: "rotate-origin-lengths-px",
		owner: "transform:rotate(60deg);transform-origin:20px 10px",
	},
	{
		id: "scale-origin-calc",
		owner:
			"transform:scale(2);transform-origin:calc(50% - 10px) calc(50% + 5px)",
	},
	{
		id: "scale-nonuniform-origin-center",
		owner: "transform:scale(1.5,2);transform-origin:center center",
	},
	{
		id: "translate-origin-center",
		owner: "transform:translate(10px,20px);transform-origin:center center",
	},
	{
		id: "chain-translate-then-rotate",
		owner:
			"transform:translate(10px,20px) rotate(30deg);transform-origin:left top",
	},
	{
		id: "chain-rotate-then-scale",
		owner: "transform:rotate(30deg) scale(2);transform-origin:center center",
	},
	{
		id: "chain-triple-tx-rot-scale",
		owner:
			"transform:translate(5px,5px) rotate(15deg) scale(1.5);transform-origin:50% 50%",
	},
	{
		id: "origin-left-with-length",
		owner: "transform:rotate(20deg);transform-origin:left 50px",
	},
	{
		id: "origin-top-with-length",
		owner: "transform:rotate(20deg);transform-origin:20px top",
	},
	{
		id: "origin-negative-px",
		owner: "transform:rotate(25deg);transform-origin:-10px -5px",
	},
	{
		id: "origin-3d-explicit-zero-z",
		owner: "transform:rotate(30deg);transform-origin:50% 50% 0",
	},
	{
		id: "origin-3d-nonzero-z-rejected",
		owner: "transform:rotate(30deg);transform-origin:50% 50% 10px",
	},
	{
		id: "matrix-fn-origin-topleft",
		owner: "transform:matrix(1,0,0.5,1,0,0);transform-origin:0 0",
	},
	{
		id: "skew-origin-center-keyword",
		owner: "transform:skew(10deg,5deg);transform-origin:center center",
	},
];

const leaf = "position:fixed;left:5px;top:7px;width:20px;height:10px";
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
			`<style>body{margin:0}#p{position:absolute;left:40px;top:30px;width:100px;height:80px;${entry.owner}}</style><div id=p><div id=c style="${leaf}"></div></div>`,
		);
		const rect = await page.evaluate(() => {
			const r = document.querySelector("#c").getBoundingClientRect();
			return [r.x, r.y, r.width, r.height];
		});
		captured.push({ id: entry.id, owner: entry.owner, leaf, rect });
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
