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

// Twelve cases: admitted `sideways-rl` + `sideways-lr` owners that also
// establish a transformed fixed containing block, plus negative controls
// for mixed writing modes nested, 3D transforms, and other writing modes.
// Each owner is a `position:absolute` block with transform-origin 0 0 at
// (40, 30) sized 100x80. The fixed descendant is `position:fixed` with
// physical top-left insets `left:5px;top:7px` and size 20x10, so the
// containing block semantics do not depend on logical-vs-physical
// resolution for inset percentages.
const cases = [
	{
		id: "translate-sideways-rl-ltr",
		owner: "transform:translate(1px,2px);writing-mode:sideways-rl",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "scale-sideways-rl-ltr",
		owner: "transform:scale(2);writing-mode:sideways-rl",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "rotate-right-angle-sideways-rl-ltr",
		owner: "transform:rotate(90deg);writing-mode:sideways-rl",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "matrix-identity-sideways-rl-ltr",
		owner: "transform:matrix(1,0,0,1,0,0);writing-mode:sideways-rl",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "translate-sideways-rl-rtl",
		owner: "transform:translate(1px,2px);writing-mode:sideways-rl;direction:rtl",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "translate-sideways-lr-ltr",
		owner: "transform:translate(1px,2px);writing-mode:sideways-lr",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "scale-sideways-lr-ltr",
		owner: "transform:scale(2);writing-mode:sideways-lr",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "rotate-right-angle-sideways-lr-ltr",
		owner: "transform:rotate(90deg);writing-mode:sideways-lr",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "translate-sideways-lr-rtl",
		owner: "transform:translate(1px,2px);writing-mode:sideways-lr;direction:rtl",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "mixed-writing-mode-nested-rejected",
		owner: "transform:translate(1px,2px);writing-mode:sideways-rl",
		nested: "writing-mode:horizontal-tb",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "mixed-direction-nested-rejected",
		owner: "transform:translate(1px,2px);writing-mode:sideways-lr",
		nested: "direction:rtl",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "translate-3d-rejected",
		owner: "transform:translate3d(1px,2px,3px);writing-mode:sideways-rl",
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
