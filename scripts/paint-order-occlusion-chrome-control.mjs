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

// Chrome 158's observable paint order through `document.elementFromPoint`
// (miaskiewicz/turbo-dom#670 paint-order / occlusion slice). Each case lays out
// two or three absolutely-positioned coloured boxes over `body { margin: 0 }`
// at pixel-precise coordinates so the overlap geometry is unambiguous. The
// probe asks Chrome to return `elementFromPoint(x, y)?.getAttribute('data-cid')`
// at every sample, which captures the topmost element Chrome paints at that
// pixel subject to CSS 2.2 §E.2 stacking rules (positive z, auto z, opacity /
// transform promotion, negative z sinking, trapped nested contexts).
//
// Coordinate convention: every element is positioned in absolute pixels in
// a `640 x 480` viewport with no margins. Rect for a box `top:T;left:L;
// width:W;height:H` is `[L, T, L+W, T+H]`; a sample `{ x, y }` falls strictly
// inside that rect when `L <= x < L+W` and `T <= y < T+H`.
const cases = [
	// 1. Two statics in source order: the second (`back-second`) paints later.
	{
		name: "static-source-order",
		html: `
			<body style="margin:0">
				<div data-cid="first" style="position:absolute;left:0;top:0;width:100px;height:100px;background:red"></div>
				<div data-cid="second" style="position:absolute;left:50px;top:0;width:100px;height:100px;background:blue"></div>
			</body>
		`,
		samples: [
			{ x: 25, y: 50 }, // only first
			{ x: 75, y: 50 }, // overlap -> second
			{ x: 125, y: 50 }, // only second
		],
	},
	// 2. z-index: 1 lifts above an in-flow sibling.
	{
		name: "positive-z-over-static",
		html: `
			<body style="margin:0">
				<div data-cid="under" style="position:absolute;left:0;top:0;width:100px;height:100px;background:red"></div>
				<div data-cid="over" style="position:absolute;left:50px;top:0;width:100px;height:100px;background:blue;z-index:1"></div>
			</body>
		`,
		samples: [{ x: 75, y: 50 }],
	},
	// 3. Negative z-index sinks below an in-flow sibling (but still on top of body).
	{
		name: "negative-z-behind-static",
		html: `
			<body style="margin:0">
				<div data-cid="in-flow" style="position:relative;left:0;top:0;width:100px;height:100px;background:red"></div>
				<div data-cid="sunken" style="position:absolute;left:50px;top:0;width:100px;height:100px;background:blue;z-index:-1"></div>
			</body>
		`,
		samples: [{ x: 75, y: 50 }],
	},
	// 4. Positioned (`z-index: auto`) paints above an in-flow box in the same
	// stacking context.
	{
		name: "abspos-auto-over-static",
		html: `
			<body style="margin:0">
				<div data-cid="static" style="width:100px;height:100px;background:red"></div>
				<div data-cid="positioned" style="position:absolute;left:50px;top:0;width:100px;height:100px;background:blue"></div>
			</body>
		`,
		samples: [{ x: 75, y: 50 }],
	},
	// 5. Larger z-index wins between two abspos siblings.
	{
		name: "higher-z-wins",
		html: `
			<body style="margin:0">
				<div data-cid="zlow" style="position:absolute;left:0;top:0;width:120px;height:100px;background:red;z-index:1"></div>
				<div data-cid="zhi" style="position:absolute;left:80px;top:0;width:120px;height:100px;background:blue;z-index:2"></div>
			</body>
		`,
		samples: [{ x: 100, y: 50 }],
	},
	// 6. `opacity < 1` promotes a non-positioned element into the auto-z slot:
	// it paints above a static sibling in source order.
	{
		name: "opacity-promotes",
		html: `
			<body style="margin:0">
				<div data-cid="opaque" style="position:absolute;left:0;top:0;width:120px;height:100px;background:red"></div>
				<div data-cid="halftone" style="position:absolute;left:80px;top:0;width:120px;height:100px;background:blue;opacity:0.9"></div>
			</body>
		`,
		samples: [{ x: 100, y: 50 }],
	},
	// 7. `transform` promotes similarly.
	{
		name: "transform-promotes",
		html: `
			<body style="margin:0">
				<div data-cid="flat" style="position:absolute;left:0;top:0;width:120px;height:100px;background:red"></div>
				<div data-cid="moved" style="position:absolute;left:80px;top:0;width:120px;height:100px;background:blue;transform:translateX(0)"></div>
			</body>
		`,
		samples: [{ x: 100, y: 50 }],
	},
	// 8. Fixed over absolute in the same context: both `z-index: auto`, DOM
	// order decides; the later fixed wins.
	{
		name: "fixed-over-absolute",
		html: `
			<body style="margin:0">
				<div data-cid="abs" style="position:absolute;left:0;top:0;width:120px;height:100px;background:red"></div>
				<div data-cid="fix" style="position:fixed;left:80px;top:0;width:120px;height:100px;background:blue"></div>
			</body>
		`,
		samples: [{ x: 100, y: 50 }],
	},
	// 9. A nested positive-z child is trapped inside its parent context when the
	// parent itself establishes a stacking context (opacity<1). The parent's
	// outer-context z-level governs; a sibling at that outer level with z:2
	// paints above the child.
	{
		name: "nested-context-trapped",
		html: `
			<body style="margin:0">
				<div data-cid="trap" style="position:absolute;left:0;top:0;width:200px;height:100px;background:red;opacity:0.99;z-index:1">
					<div data-cid="trapped" style="position:absolute;left:0;top:0;width:200px;height:100px;background:lime;z-index:999"></div>
				</div>
				<div data-cid="sibling" style="position:absolute;left:50px;top:0;width:200px;height:100px;background:blue;z-index:2"></div>
			</body>
		`,
		samples: [{ x: 150, y: 50 }],
	},
	// 10. Reversed DOM order: the earlier abspos has higher z.
	{
		name: "reversed-dom-order-z-wins",
		html: `
			<body style="margin:0">
				<div data-cid="early-high" style="position:absolute;left:0;top:0;width:150px;height:100px;background:red;z-index:5"></div>
				<div data-cid="late-low" style="position:absolute;left:80px;top:0;width:150px;height:100px;background:blue;z-index:1"></div>
			</body>
		`,
		samples: [{ x: 100, y: 50 }],
	},
	// 11. z=0 (a context) sits in the auto-z slot alongside z:auto; source order
	// among them decides.
	{
		name: "z-zero-auto-source-order",
		html: `
			<body style="margin:0">
				<div data-cid="zzero" style="position:absolute;left:0;top:0;width:120px;height:100px;background:red;z-index:0"></div>
				<div data-cid="zauto" style="position:absolute;left:80px;top:0;width:120px;height:100px;background:blue"></div>
			</body>
		`,
		samples: [{ x: 100, y: 50 }],
	},
	// 12. Three-way overlap with mixed z: z=-1 sinks, z=auto sits mid, z=2 tops.
	{
		name: "three-way-z-order",
		html: `
			<body style="margin:0">
				<div data-cid="bottom" style="position:absolute;left:0;top:0;width:200px;height:100px;background:red;z-index:-1"></div>
				<div data-cid="middle" style="position:relative;width:200px;height:100px;background:lime"></div>
				<div data-cid="top" style="position:absolute;left:0;top:0;width:200px;height:100px;background:blue;z-index:2"></div>
			</body>
		`,
		samples: [{ x: 100, y: 50 }],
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
		const sampled = await page.evaluate((samples) => {
			return samples.map(({ x, y }) => {
				const hit = document.elementFromPoint(x, y);
				return {
					x,
					y,
					cid: hit ? hit.getAttribute("data-cid") : null,
				};
			});
		}, c.samples);
		results.push({ name: c.name, samples: sampled });
	}
	writeFileSync(
		values.out ||
			new URL(
				"../crates/turbo-dom-layout/tests/fixtures/paint_order_occlusion_chrome158.json",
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
