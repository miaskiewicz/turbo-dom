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

// Twenty cases: `direction: rtl` crossed with a writing-mode change on a
// non-containing-block wrapper between the admitted transformed fixed owner
// and its `position:fixed` descendant.
//
// Prior admissions handle `direction: rtl` at the owner for each of
// horizontal-tb / vertical-rl / vertical-lr / sideways-rl / sideways-lr,
// and handle a same-writing-mode same-direction wrapper. This probe
// captures the mixed cases: outer horizontal-tb rtl wrapping a nested
// vertical-* wrapper (ltr or rtl), outer vertical-* (ltr or rtl)
// wrapping a nested horizontal-tb rtl wrapper, plus the four outer-rtl +
// inner-* -rtl diagonal cases.
//
// The wrapper carries `position:relative` so it does NOT itself establish
// a fixed containing block; the fixed leaf's physical `left/top` insets
// resolve against the outer owner's transformed rect. The wrapper's
// writing-mode / direction only affect its own descendants' logical
// axes, which the leaf's physical insets sidestep — Chrome produces the
// same leaf rect across every admitted case and the tolerance stays 1/64 px.
//
// Four rejected controls record the shapes that break out of the proven
// profile: a wrapper that establishes its own transformed fixed owner
// (Chrome keeps that containing block; this probe is for the non-owner
// wrapper), a wrapper with a 3D transform, a wrapper that re-introduces
// `direction: ltr` inside a rtl owner (the baseline reject path), and a
// leaf with its own writing-mode (scope boundary).
const cases = [
	// A. outer horizontal-tb rtl × inner vertical-* (ltr) — 4 admits
	{
		id: "outer-htb-rtl-inner-vrl-ltr",
		owner: "transform:translate(1px,2px);direction:rtl",
		nested: "position:relative;writing-mode:vertical-rl",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "outer-htb-rtl-inner-vlr-ltr",
		owner: "transform:translate(1px,2px);direction:rtl",
		nested: "position:relative;writing-mode:vertical-lr",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "outer-htb-rtl-inner-srl-ltr",
		owner: "transform:translate(1px,2px);direction:rtl",
		nested: "position:relative;writing-mode:sideways-rl",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "outer-htb-rtl-inner-slr-ltr",
		owner: "transform:translate(1px,2px);direction:rtl",
		nested: "position:relative;writing-mode:sideways-lr",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	// B. outer vertical-* (ltr) × inner horizontal-tb rtl — 4 admits
	{
		id: "outer-vrl-ltr-inner-htb-rtl",
		owner: "transform:translate(1px,2px);writing-mode:vertical-rl",
		nested: "position:relative;writing-mode:horizontal-tb;direction:rtl",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "outer-vlr-ltr-inner-htb-rtl",
		owner: "transform:translate(1px,2px);writing-mode:vertical-lr",
		nested: "position:relative;writing-mode:horizontal-tb;direction:rtl",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "outer-srl-ltr-inner-htb-rtl",
		owner: "transform:translate(1px,2px);writing-mode:sideways-rl",
		nested: "position:relative;writing-mode:horizontal-tb;direction:rtl",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "outer-slr-ltr-inner-htb-rtl",
		owner: "transform:translate(1px,2px);writing-mode:sideways-lr",
		nested: "position:relative;writing-mode:horizontal-tb;direction:rtl",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	// C. both rtl: outer horizontal-tb rtl × inner vertical-* rtl — 4 admits
	{
		id: "outer-htb-rtl-inner-vrl-rtl",
		owner: "transform:translate(1px,2px);direction:rtl",
		nested: "position:relative;writing-mode:vertical-rl;direction:rtl",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "outer-htb-rtl-inner-vlr-rtl",
		owner: "transform:translate(1px,2px);direction:rtl",
		nested: "position:relative;writing-mode:vertical-lr;direction:rtl",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "outer-htb-rtl-inner-srl-rtl",
		owner: "transform:translate(1px,2px);direction:rtl",
		nested: "position:relative;writing-mode:sideways-rl;direction:rtl",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "outer-htb-rtl-inner-slr-rtl",
		owner: "transform:translate(1px,2px);direction:rtl",
		nested: "position:relative;writing-mode:sideways-lr;direction:rtl",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	// D. vice versa: outer vertical-* rtl × inner horizontal-tb rtl — 4 admits
	{
		id: "outer-vrl-rtl-inner-htb-rtl",
		owner: "transform:translate(1px,2px);writing-mode:vertical-rl;direction:rtl",
		nested: "position:relative;writing-mode:horizontal-tb;direction:rtl",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "outer-vlr-rtl-inner-htb-rtl",
		owner: "transform:translate(1px,2px);writing-mode:vertical-lr;direction:rtl",
		nested: "position:relative;writing-mode:horizontal-tb;direction:rtl",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "outer-srl-rtl-inner-htb-rtl",
		owner: "transform:translate(1px,2px);writing-mode:sideways-rl;direction:rtl",
		nested: "position:relative;writing-mode:horizontal-tb;direction:rtl",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "outer-slr-rtl-inner-htb-rtl",
		owner: "transform:translate(1px,2px);writing-mode:sideways-lr;direction:rtl",
		nested: "position:relative;writing-mode:horizontal-tb;direction:rtl",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	// Negatives: profiles that stay out of the proven shape.
	{
		id: "nested-transform-reject",
		// The wrapper itself establishes a transformed fixed containing
		// block; the leaf's containing block would become the wrapper,
		// not the outer owner. This probe is for non-owner wrappers only.
		owner: "transform:translate(1px,2px);direction:rtl",
		nested:
			"position:relative;writing-mode:vertical-rl;transform:translate(3px,4px)",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "nested-3d-reject",
		owner: "transform:translate(1px,2px);direction:rtl",
		nested:
			"position:relative;writing-mode:vertical-rl;transform:translate3d(0,0,1px)",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "nested-direction-ltr-reject",
		// Inside a rtl owner, a wrapper that flips back to ltr drops
		// out of the proven direction profile — reject explicitly.
		owner: "transform:translate(1px,2px);direction:rtl",
		nested: "position:relative;writing-mode:vertical-rl;direction:ltr",
		fixed: "position:fixed;left:5px;top:7px;width:20px;height:10px",
	},
	{
		id: "leaf-writing-mode-reject",
		// The fixed leaf itself re-declares a writing-mode different
		// from the wrapper's. Leaf-mode admission is a separate scope.
		owner: "transform:translate(1px,2px);direction:rtl",
		nested: "position:relative;writing-mode:vertical-rl",
		fixed:
			"position:fixed;left:5px;top:7px;width:20px;height:10px;writing-mode:horizontal-tb",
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
		await page.setContent(
			`<style>body{margin:0}#p{position:absolute;left:40px;top:30px;width:100px;height:80px;transform-origin:0 0;${entry.owner}}</style><div id=p><div id=n style="${entry.nested}"><div id=c style="${entry.fixed}"></div></div></div>`,
		);
		const rect = await page.evaluate(() => {
			const r = document.querySelector("#c").getBoundingClientRect();
			return [r.x, r.y, r.width, r.height];
		});
		captured.push({
			id: entry.id,
			owner: entry.owner,
			nested: entry.nested,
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
