import { createHash } from "node:crypto";
import { writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { homedir } from "node:os";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
const require = createRequire(import.meta.url);
const { chromium } = require(
	process.env.PLAYWRIGHT_CORE ||
		resolve(
			dirname(fileURLToPath(import.meta.url)),
			"../../turbo-surf/node_modules/playwright-core",
		),
);

// Chrome 158's observable "what occludes this element?" stack at the center of
// each `hit_cid`'s rect (miaskiewicz/turbo-dom#670 occludes slice; follow-up
// to the paint-order fixture `paint_order_occlusion_chrome158.json`). The
// Rust-side `LayoutSnapshot::occludes(hit)` picks the hit's rect center as the
// probe point, walks the back-to-front paint stream for every source painted
// after the hit, and keeps those whose covered rect contains the point AND
// whose `opacity > 0.999` AND whose `pointer-events` is not `none` AND whose
// own `border-radius` does not bite into the point.
//
// The probe records the Chrome 158 answer for each case by calling
// `document.elementsFromPoint(x, y)` at the hit center. Chrome's hit-test
// stack already filters out `pointer-events: none` siblings and already
// respects a sibling's border-radius (a point outside the rounded shape is
// not a hit on that element). Chrome does NOT filter semi-transparent
// elements out of the stack; the probe filters them explicitly with a
// computed-opacity gate so the expected list matches the Rust contract.
//
// Coordinate convention: every element is positioned in absolute pixels in a
// `640 x 480` viewport with no margins. Each case names a `hit_cid` plus the
// list of `expected_cids` painted above it that still occlude the hit's
// center under the gates above. The list is in back-to-front paint order
// (the lowest-painted expected source first), matching `occludes()`'s own
// output order.
const cases = [
	// 1. Plain positive-z sibling fully covers the hit's rect center.
	{
		name: "z-two-opaque-above",
		hit_cid: "under",
		html: `
			<body style="margin:0">
				<div data-cid="under" style="position:absolute;left:0;top:0;width:100px;height:100px;background:red"></div>
				<div data-cid="over" style="position:absolute;left:0;top:0;width:100px;height:100px;background:blue;z-index:2"></div>
			</body>
		`,
	},
	// 2. z-index: 1 sibling covers the hit's rect center.
	{
		name: "z-one-opaque-above",
		hit_cid: "under",
		html: `
			<body style="margin:0">
				<div data-cid="under" style="position:absolute;left:0;top:0;width:100px;height:100px;background:red"></div>
				<div data-cid="over" style="position:absolute;left:0;top:0;width:100px;height:100px;background:blue;z-index:1"></div>
			</body>
		`,
	},
	// 3. Semi-transparent (opacity: 0.5) sibling does NOT occlude: visual
	// occlusion requires near-opaque paint under this seam.
	{
		name: "opacity-half-not-occluding",
		hit_cid: "under",
		html: `
			<body style="margin:0">
				<div data-cid="under" style="position:absolute;left:0;top:0;width:100px;height:100px;background:red"></div>
				<div data-cid="over" style="position:absolute;left:0;top:0;width:100px;height:100px;background:blue;z-index:1;opacity:0.5"></div>
			</body>
		`,
	},
	// 4. `opacity: 1` (default) sibling fully occludes.
	{
		name: "opacity-one-occludes",
		hit_cid: "under",
		html: `
			<body style="margin:0">
				<div data-cid="under" style="position:absolute;left:0;top:0;width:100px;height:100px;background:red"></div>
				<div data-cid="over" style="position:absolute;left:0;top:0;width:100px;height:100px;background:blue;z-index:1;opacity:1"></div>
			</body>
		`,
	},
	// 5. Just-above-threshold opacity (0.9995 > 0.999) occludes.
	{
		name: "opacity-just-above-threshold",
		hit_cid: "under",
		html: `
			<body style="margin:0">
				<div data-cid="under" style="position:absolute;left:0;top:0;width:100px;height:100px;background:red"></div>
				<div data-cid="over" style="position:absolute;left:0;top:0;width:100px;height:100px;background:blue;z-index:1;opacity:0.9995"></div>
			</body>
		`,
	},
	// 6. Exactly-at-threshold opacity (0.999 is NOT > 0.999) does not
	// occlude: the strict inequality mirrors the Rust gate.
	{
		name: "opacity-at-threshold-not-occluding",
		hit_cid: "under",
		html: `
			<body style="margin:0">
				<div data-cid="under" style="position:absolute;left:0;top:0;width:100px;height:100px;background:red"></div>
				<div data-cid="over" style="position:absolute;left:0;top:0;width:100px;height:100px;background:blue;z-index:1;opacity:0.999"></div>
			</body>
		`,
	},
	// 7. `pointer-events: none` sibling does NOT occlude: Chrome's hit test
	// already drops it from `elementsFromPoint`, matching the Rust gate.
	{
		name: "pointer-events-none-not-occluding",
		hit_cid: "under",
		html: `
			<body style="margin:0">
				<div data-cid="under" style="position:absolute;left:0;top:0;width:100px;height:100px;background:red"></div>
				<div data-cid="over" style="position:absolute;left:0;top:0;width:100px;height:100px;background:blue;z-index:1;pointer-events:none"></div>
			</body>
		`,
	},
	// 8. A rounded sibling whose radius does NOT bite into the hit's point
	// still occludes. The hit is a 40x40 box at (0, 0); its center is
	// (20, 20). The sibling at (0, 0) with 100% radius is a 40x40 ellipse
	// (equivalent to a circle of radius 20 centered at (20, 20)); the
	// sibling's own center (20, 20) is inside the ellipse, so Chrome
	// returns the sibling in `elementsFromPoint` at the hit center.
	{
		name: "radius-fits-center",
		hit_cid: "under",
		html: `
			<body style="margin:0">
				<div data-cid="under" style="position:absolute;left:0;top:0;width:40px;height:40px;background:red"></div>
				<div data-cid="over" style="position:absolute;left:0;top:0;width:40px;height:40px;background:blue;z-index:1;border-radius:50%"></div>
			</body>
		`,
	},
	// 9. A rounded sibling whose elliptical shape excludes the hit's point
	// despite its bounding rect covering it. The hit is a 40x40 box at
	// (0, 0), center (20, 20). The sibling is a 200x200 box at (0, 0) with
	// `border-radius: 50%` — a disc of radius 100 centered at (100, 100).
	// The hit's center (20, 20) lies at distance sqrt(80^2+80^2)≈113 from
	// (100, 100), outside the disc, so Chrome's `elementsFromPoint` at the
	// hit center does NOT return the sibling even though its border box
	// strictly contains (20, 20). This is a real border-radius bite that
	// the Rust gate must drop.
	{
		name: "radius-bite-corner-not-occluding",
		hit_cid: "under",
		html: `
			<body style="margin:0">
				<div data-cid="under" style="position:absolute;left:0;top:0;width:40px;height:40px;background:red"></div>
				<div data-cid="over" style="position:absolute;left:0;top:0;width:200px;height:200px;background:blue;z-index:1;border-radius:50%"></div>
			</body>
		`,
	},
	// 10. Two opaque elements above the hit: both occlude, reported in
	// back-to-front paint order (lowest first: z=1, then z=2).
	{
		name: "two-opaque-stacked-above",
		hit_cid: "under",
		html: `
			<body style="margin:0">
				<div data-cid="under" style="position:absolute;left:0;top:0;width:100px;height:100px;background:red"></div>
				<div data-cid="mid" style="position:absolute;left:0;top:0;width:100px;height:100px;background:lime;z-index:1"></div>
				<div data-cid="top" style="position:absolute;left:0;top:0;width:100px;height:100px;background:blue;z-index:2"></div>
			</body>
		`,
	},
	// 11. Sibling painted above but whose rect does NOT cover the hit's
	// center. The hit is 100x100 at (0, 0), center (50, 50). The sibling
	// at (120, 0) with width 100 covers (120..220, 0..100) and never (50,
	// 50), so it is not in the hit's `elementsFromPoint` stack.
	{
		name: "above-but-non-covering",
		hit_cid: "under",
		html: `
			<body style="margin:0">
				<div data-cid="under" style="position:absolute;left:0;top:0;width:100px;height:100px;background:red"></div>
				<div data-cid="over" style="position:absolute;left:120px;top:0;width:100px;height:100px;background:blue;z-index:5"></div>
			</body>
		`,
	},
	// 12. Negative-z-index sibling sinks BELOW the hit in paint order, so
	// it is not an occluder even though it would geometrically cover the
	// hit's rect center.
	{
		name: "negative-z-below-hit",
		hit_cid: "under",
		html: `
			<body style="margin:0">
				<div data-cid="under" style="position:relative;left:0;top:0;width:100px;height:100px;background:red"></div>
				<div data-cid="sunken" style="position:absolute;left:0;top:0;width:100px;height:100px;background:blue;z-index:-1"></div>
			</body>
		`,
	},
];

const source = JSON.stringify(cases);
const browser = await chromium.launch({
	executablePath:
		values.chrome ||
		resolve(
			homedir(),
			".cache/turbo-consolidation/chrome158/chrome-headless-shell-mac-arm64/chrome-headless-shell",
		),
	headless: true,
	args: ["--use-mock-keychain", "--password-store=basic"],
});
try {
	const page = await browser.newPage({
		viewport: { width: 640, height: 480 },
	});
	const results = [];
	for (const c of cases) {
		await page.setContent(c.html);
		await page.evaluate(
			() => new Promise((resolve) => requestAnimationFrame(() => resolve())),
		);
		const captured = await page.evaluate(
			({ hit_cid }) => {
				const hit = document.querySelector(`[data-cid="${hit_cid}"]`);
				if (!hit) {
					return { error: `no element with data-cid=${hit_cid}` };
				}
				const rect = hit.getBoundingClientRect();
				const x = rect.left + rect.width / 2;
				const y = rect.top + rect.height / 2;
				const stack = document.elementsFromPoint(x, y);
				const hitIndex = stack.indexOf(hit);
				if (hitIndex < 0) {
					return {
						x,
						y,
						stack: stack.map((el) =>
							el instanceof Element ? el.getAttribute("data-cid") : null,
						),
						expected_cids: [],
					};
				}
				// Top-most first down to (but not including) the hit itself.
				const above = stack.slice(0, hitIndex);
				// Keep only those with computed opacity > 0.999 so the
				// probe's filter matches the Rust-side gate exactly.
				// Chrome has already filtered out `pointer-events: none`
				// and radius-bite candidates from `elementsFromPoint`.
				const filtered = above.filter((el) => {
					const op = parseFloat(window.getComputedStyle(el).opacity);
					return Number.isFinite(op) && op > 0.999;
				});
				// Reverse to back-to-front (the Rust output's order).
				const expected_cids = filtered
					.slice()
					.reverse()
					.map((el) => el.getAttribute("data-cid"));
				return {
					x,
					y,
					stack: stack.map((el) =>
						el instanceof Element ? el.getAttribute("data-cid") : null,
					),
					expected_cids,
				};
			},
			{ hit_cid: c.hit_cid },
		);
		results.push({ name: c.name, hit_cid: c.hit_cid, ...captured });
	}
	writeFileSync(
		values.out ||
			new URL(
				"../crates/turbo-dom-layout/tests/fixtures/occludes_chrome158.json",
				import.meta.url,
			),
		`${JSON.stringify(
			{
				browser: await browser.version(),
				sourceSha256: createHash("sha256").update(source).digest("hex"),
				cases: results,
			},
			null,
			2,
		)}\n`,
	);
} finally {
	await browser.close();
}
