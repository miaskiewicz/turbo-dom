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

// Sixteen cases: nested transform composition on a `transform-style:
// preserve-3d` fixed-containing-block owner, per CSS Transforms 2 §4.1.1.
// Each case names an outer (always a transformed `position:absolute` owner
// with `transform-origin: 0 0` at (40, 30) sized 100x80) with optional
// `middle` and `inner` wrappers, and a `position:fixed` leaf with physical
// top-left insets `left:5px;top:7px` and size 20x10. `ts` chooses the
// wrapper's `transform-style` (defaults to `preserve-3d` when depth is in
// scope; `flat` selects a flat child boundary mid-chain). Each ancestor's
// matrix composes with its child in 3D only when the PARENT declares
// `preserve-3d`; a `flat` parent projects the accumulator to the 2D plane
// before the child applies, per the preserve-3d parent-child rule.
const cases = [
	// Admitted: preserve-3d parent, planar child transforms.
	{
		id: "preserve3d-rotateZ-planar",
		owner: { t: "rotate(45deg)", ts: "preserve-3d" },
	},
	{
		id: "preserve3d-translate-planar",
		owner: { t: "translate(10px,20px)", ts: "preserve-3d" },
	},
	{
		id: "preserve3d-scale-planar",
		owner: { t: "scale(2,3)", ts: "preserve-3d" },
	},
	{
		id: "preserve3d-rotate3d-z-axis",
		owner: { t: "rotate3d(0,0,1,30deg)", ts: "preserve-3d" },
	},
	{
		id: "preserve3d-scale3d-unit-z",
		owner: { t: "scale3d(2,3,1)", ts: "preserve-3d" },
	},
	{
		id: "preserve3d-translate3d-zero-z",
		owner: { t: "translate3d(5px,7px,0px)", ts: "preserve-3d" },
	},
	// Nested preserve-3d chains composing planar transforms.
	{
		id: "preserve3d-chain-2-planar",
		owner: { t: "rotate(30deg)", ts: "preserve-3d" },
		middle: { t: "translate(10px,20px)", ts: "preserve-3d" },
	},
	{
		id: "preserve3d-chain-3-planar",
		owner: { t: "rotate(30deg)", ts: "preserve-3d" },
		middle: { t: "scale(2)", ts: "preserve-3d" },
		inner: { t: "translate(5px,10px)", ts: "preserve-3d" },
	},
	// Flat boundary mid-chain projects the accumulator before the child.
	{
		id: "preserve3d-flat-mid-chain",
		owner: { t: "rotate(45deg)", ts: "preserve-3d" },
		middle: { t: "translate(10px,20px)", ts: "flat" },
		inner: { t: "rotate(30deg)", ts: "preserve-3d" },
	},
	// Flat outer still admits planar inner transforms.
	{
		id: "flat-outer-preserve3d-mid-planar",
		owner: { t: "rotate(30deg)", ts: "flat" },
		middle: { t: "scale(2)", ts: "preserve-3d" },
	},
	// Rejected: X/Y-axis rotation under preserve-3d leaks depth into the
	// final 2D projection (non-planar rotation in the top-left 2x2).
	{
		id: "preserve3d-rotateY-rejected",
		owner: { t: "rotateY(45deg)", ts: "preserve-3d" },
	},
	{
		id: "preserve3d-rotateX-rejected",
		owner: { t: "rotateX(45deg)", ts: "preserve-3d" },
	},
	{
		id: "preserve3d-chain-x-rotation-rejected",
		owner: { t: "rotate(30deg)", ts: "preserve-3d" },
		middle: { t: "rotateX(45deg)", ts: "preserve-3d" },
	},
	// Rejected: `perspective()` puts a non-affine entry in the W row.
	{
		id: "preserve3d-perspective-rejected",
		owner: {
			t: "perspective(500px) translate3d(0px,0px,50px)",
			ts: "preserve-3d",
		},
	},
	// Admitted: pure-Z transforms under preserve-3d have no 2D effect on a
	// z=0 leaf. The final 4D composition keeps a planar top-left 2x2 and
	// the projection collapses the Z row cleanly.
	{
		id: "preserve3d-translate3d-nonzero-z",
		owner: { t: "translate3d(0px,0px,100px)", ts: "preserve-3d" },
	},
	{
		id: "preserve3d-scale3d-nonunit-z",
		owner: { t: "scale3d(1,1,2)", ts: "preserve-3d" },
	},
];

const LEAF = "position:fixed;left:5px;top:7px;width:20px;height:10px";

function wrap(entry) {
	const { t, ts } = entry;
	// Every wrapper pins `transform-origin: 0 0` so the composer input is
	// the bare `transform:` matrix with no owner-size-dependent correction
	// term. The planar-3D admission has its own origin-aware slice.
	return `transform:${t};transform-style:${ts};transform-origin:0 0`;
}

function buildMarkup(entry) {
	const leaf = `<div id=c style="${LEAF}"></div>`;
	let inside = leaf;
	if (entry.inner) {
		inside = `<div style="${wrap(entry.inner)}">${inside}</div>`;
	}
	if (entry.middle) {
		inside = `<div style="${wrap(entry.middle)}">${inside}</div>`;
	}
	const owner = `#p{position:absolute;left:40px;top:30px;width:100px;height:80px;transform-origin:0 0;${wrap(entry.owner)}}`;
	return `<style>body{margin:0}${owner}</style><div id=p>${inside}</div>`;
}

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
		await page.setContent(buildMarkup(entry));
		const rect = await page.evaluate(() => {
			const r = document.querySelector("#c").getBoundingClientRect();
			return [r.x, r.y, r.width, r.height];
		});
		captured.push({
			id: entry.id,
			owner: wrap(entry.owner),
			...(entry.middle ? { middle: wrap(entry.middle) } : {}),
			...(entry.inner ? { inner: wrap(entry.inner) } : {}),
			leaf: LEAF,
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
