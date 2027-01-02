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

// Twelve cases: admitted planar 3D transforms on a transformed fixed-owner
// profile, exactly equivalent to a 2D affine (translate3d with z=0,
// scale3d with sz=1, rotate3d on the z-axis, and matrix3d with the planar
// embedding), plus negative controls for genuine depth (y/x axis rotation,
// perspective, preserve-3d). Each owner is a `position:absolute` block
// with transform-origin 0 0 at (40, 30) sized 100x80. The fixed descendant
// is `position:fixed` with physical top-left insets `left:5px;top:7px` and
// size 20x10, so admission does not depend on logical-vs-physical insets.
const cases = [
	{
		id: "translate3d-zero-depth",
		owner: "transform:translate3d(10px,20px,0px)",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "scale3d-unit-depth",
		owner: "transform:scale3d(2,3,1)",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "rotate3d-z-axis",
		owner: "transform:rotate3d(0,0,1,45deg)",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "rotate3d-z-axis-negative",
		owner: "transform:rotate3d(0,0,-1,45deg)",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "matrix3d-planar-embedding",
		owner: "transform:matrix3d(2,0,0,0,0,3,0,0,0,0,1,0,7,9,0,1)",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "rotate3d-z-vertical-rl",
		owner: "transform:rotate3d(0,0,1,30deg);writing-mode:vertical-rl",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "translate3d-zero-depth-rtl",
		owner: "transform:translate3d(10px,20px,0px);direction:rtl",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "rotate3d-y-axis-rejected",
		owner: "transform:rotate3d(0,1,0,45deg)",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "rotate3d-x-axis-rejected",
		owner: "transform:rotate3d(1,0,0,45deg)",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "translate3d-nonzero-depth-rejected",
		owner: "transform:translate3d(10px,20px,30px)",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "perspective-and-depth-rejected",
		owner: "transform:perspective(500px) translate3d(0px,0px,100px)",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "preserve-3d-nested-rejected",
		owner: "transform:rotate3d(0,0,1,30deg);transform-style:preserve-3d",
		nested: "transform:rotate3d(0,1,0,30deg)",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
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
		viewport: { width: 200, height: 200 },
		deviceScaleFactor: 1,
	});
	const captured = [];
	for (const entry of cases) {
		const nested = entry.nested
			? `<div style="${entry.nested}"><div id=c style="${entry.fixed}"></div></div>`
			: `<div id=c style="${entry.fixed}"></div>`;
		await page.setContent(
			`<style>body{margin:0}#p{position:absolute;left:40px;top:30px;width:100px;height:80px;transform-origin:0 0;${entry.owner}}</style><div id=p>${nested}</div>`,
		);
		const rect = await page.evaluate(() => {
			const r = document.querySelector("#c").getBoundingClientRect();
			return [r.x, r.y, r.width, r.height];
		});
		captured.push({
			id: entry.id,
			owner: entry.owner,
			...(entry.nested ? { nested: entry.nested } : {}),
			fixed: entry.fixed,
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
		viewport: [200, 200],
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
