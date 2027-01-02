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

// 12 Chrome 158 cases probing `container-type` on a fixed-containing block
// owner. Per CSS Containment 3 §4 `container-type` establishes a query
// container but does NOT promote the element to a containing block for
// `position: fixed` descendants — that promotion belongs to `contain: layout`
// / `contain: paint` / `contain: strict`. A sibling `transform` or
// `will-change: transform` still promotes.
//
// The owner sits at absolute (40, 30, 100, 80); the fixed child is placed at
// (5, 7, 20, 10). When the owner becomes a containing block for fixed
// descendants, the child's client rect is (45, 37, 20, 10); when it does not,
// the child falls back to viewport-origin (5, 7, 20, 10). A combined
// `transform: translate(10px,20px)` on the owner adds (10, 20) on top of
// the owner-relative placement, giving (55, 57, 20, 10).
const cases = [
	// container-type alone: never promote.
	{
		id: "container-type-inline-size",
		extra: "container-type:inline-size",
		expectPromote: false,
	},
	{
		id: "container-type-size",
		extra: "container-type:size",
		expectPromote: false,
	},
	{
		id: "container-type-normal",
		extra: "container-type:normal",
		expectPromote: false,
	},
	{
		id: "container-type-inline-size-with-name",
		extra: "container-type:inline-size;container-name:card",
		expectPromote: false,
	},
	{
		id: "container-type-size-with-shorthand",
		extra: "container:card / size",
		expectPromote: false,
	},
	// container-type combined with a 2D transform: transform promotes.
	{
		id: "container-type-inline-size-with-transform",
		extra:
			"container-type:inline-size;transform:translate(10px,20px);transform-origin:0 0",
		expectPromote: true,
	},
	{
		id: "container-type-size-with-transform",
		extra:
			"container-type:size;transform:translate(10px,20px);transform-origin:0 0",
		expectPromote: true,
	},
	// container-type combined with `will-change: transform`: will-change promotes.
	{
		id: "container-type-inline-size-with-will-change",
		extra: "container-type:inline-size;will-change:transform",
		expectPromote: true,
	},
	{
		id: "container-type-size-with-will-change",
		extra: "container-type:size;will-change:transform",
		expectPromote: true,
	},
	// Casing and whitespace do not change the predicate outcome.
	{
		id: "container-type-INLINE-SIZE-uppercase",
		extra: "container-type:INLINE-SIZE",
		expectPromote: false,
	},
	{
		id: "container-type-size-trailing-space",
		extra: "container-type:size ",
		expectPromote: false,
	},
	// Baseline without container-type: no promote (sanity check).
	{ id: "no-container-type", extra: "", expectPromote: false },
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
	const out = [];
	for (const c of cases) {
		await page.setContent(
			`<style>body{margin:0}#p{position:absolute;left:40px;top:30px;width:100px;height:80px;${c.extra}}#c{position:fixed;left:5px;top:7px;width:20px;height:10px}</style><div id=p><div id=c></div></div>`,
		);
		const rects = await page.evaluate(() => {
			const toRect = (el) => {
				const r = el.getBoundingClientRect();
				return [r.x, r.y, r.width, r.height];
			};
			return {
				owner: toRect(document.querySelector("#p")),
				child: toRect(document.querySelector("#c")),
			};
		});
		out.push({
			id: c.id,
			extra: c.extra,
			expectPromote: c.expectPromote,
			owner: rects.owner,
			child: rects.child,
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
		cases: out,
	};
	writeFileSync(arg("--out"), `${JSON.stringify(result, null, 2)}\n`, {
		flag: "wx",
	});
} finally {
	await browser.close();
}
