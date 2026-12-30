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

// Chrome 158's cross-frame hit retargeting behaviour
// (miaskiewicz/turbo-dom#670 cross-frame hit retargeting slice). Each case
// enumerates the top document's iframe tree (for the Rust side to rebuild
// the census from) and, for each query point in root-viewport coordinates,
// the chain of frames Chrome's recursive elementFromPoint descends through
// and the deepest element returned.
//
// Same-origin descent: when top `elementFromPoint` returns an iframe, the
// probe recurses with the point transformed into that iframe's local
// content coordinates via its own `getBoundingClientRect`, the resolved
// border widths, and its scroll offset. Rotations / scales use Chrome's
// own matrix inverse via `getTransformToElement`-style math (not reached
// in this slice's admitted cases — cross-frame rotations stay outside the
// admission until the inverse composition lands).
//
// Cross-origin descent: contentDocument throws, so the iframe host is the
// deepest hit (opaque stop).
//
// Clip chains: when a point lies outside an ancestor overflow/clip-path
// box, Chrome's top `elementFromPoint` returns the ancestor (html, body,
// or the clipping container) rather than the iframe — the probe records
// exactly what Chrome returns, and the Rust side's clip_chain gate must
// agree.

const cases = [
	{
		name: "simple-iframe-content-hit",
		html: "<!doctype html><body style='margin:0'><iframe id=a srcdoc=\"<!doctype html><body style='margin:0'><div id=inner style='position:absolute;left:0;top:0;width:200px;height:100px;background:red'></div></body>\" style='position:absolute;left:10px;top:20px;width:300px;height:200px;border:0'></iframe></body>",
		points: [
			[5, 5],
			[50, 50],
			[200, 100],
			[400, 400],
		],
	},
	{
		name: "iframe-with-thick-border",
		html: "<!doctype html><body style='margin:0'><iframe id=a srcdoc=\"<!doctype html><body style='margin:0'><div id=inner style='width:100%;height:100%;background:red'></div></body>\" style='position:absolute;left:50px;top:60px;width:200px;height:150px;border:10px solid black'></iframe></body>",
		points: [
			[55, 65],
			[65, 75],
			[150, 150],
		],
	},
	{
		name: "iframe-with-border-radius",
		html: "<!doctype html><body style='margin:0'><iframe id=a srcdoc=\"<!doctype html><body style='margin:0'><div id=inner style='width:100%;height:100%;background:red'></div></body>\" style='position:absolute;left:20px;top:30px;width:200px;height:200px;border:0;border-radius:50px'></iframe></body>",
		points: [
			[25, 35],
			[150, 150],
			[25, 225],
		],
	},
	{
		name: "iframe-in-overflow-scroll",
		html: "<!doctype html><body style='margin:0'><div id=s style='overflow:scroll;width:200px;height:200px;position:absolute;left:0;top:0'><div style='width:600px;height:600px;position:relative'><iframe id=a srcdoc=\"<!doctype html><body style='margin:0'><div id=inner style='width:100%;height:100%;background:red'></div></body>\" style='position:absolute;left:100px;top:150px;width:300px;height:200px;border:0'></iframe></div></div></body>",
		script: "document.getElementById('s').scrollTo(50, 80);",
		points: [
			[20, 20],
			[100, 100],
			[180, 180],
		],
	},
	{
		name: "cross-origin-iframe",
		html: "<!doctype html><body style='margin:0'><iframe id=a src='data:text/html,<body style=margin:0><div id=inner style=\"width:100%;height:100%;background:red\"></div></body>' style='position:absolute;left:30px;top:40px;width:250px;height:150px;border:0'></iframe></body>",
		points: [
			[50, 60],
			[200, 150],
		],
	},
	{
		name: "nested-iframe-depth-2",
		html: "<!doctype html><body style='margin:0'><iframe id=a srcdoc=\"<!doctype html><body style='margin:0'><iframe id=b srcdoc='<!doctype html><body style=&quot;margin:0&quot;><div id=inner style=&quot;width:100%;height:100%;background:red&quot;></div></body>' style='position:absolute;left:10px;top:20px;width:150px;height:100px;border:0'></iframe></body>\" style='position:absolute;left:30px;top:40px;width:400px;height:300px;border:0'></iframe></body>",
		points: [
			[5, 5],
			[35, 45],
			[50, 70],
			[200, 200],
		],
	},
	{
		name: "plain-body-no-iframe",
		html: "<!doctype html><body style='margin:0'><div id=inner style='position:absolute;left:0;top:0;width:200px;height:100px;background:red'></div></body>",
		points: [
			[50, 50],
			[300, 300],
		],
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
		viewport: { width: 800, height: 600 },
	});
	const results = [];
	for (const c of cases) {
		await page.setContent(c.html);
		if (c.script) {
			await page.evaluate(c.script);
		}
		const observation = await page.evaluate(
			({ points }) => {
				const parseRect = (frame) => {
					const r = frame.getBoundingClientRect();
					const cs = getComputedStyle(frame);
					const bw = [
						Number.parseFloat(cs.borderTopWidth) || 0,
						Number.parseFloat(cs.borderRightWidth) || 0,
						Number.parseFloat(cs.borderBottomWidth) || 0,
						Number.parseFloat(cs.borderLeftWidth) || 0,
					];
					const readRad = (k) => {
						const v = cs.getPropertyValue(k);
						const nums = v.match(/([\d.]+)px/g) || ["0px"];
						const vals = nums.map((n) => Number.parseFloat(n));
						return vals.length === 1
							? [vals[0], vals[0]]
							: [vals[0], vals[1]];
					};
					const radii = [
						readRad("border-top-left-radius"),
						readRad("border-top-right-radius"),
						readRad("border-bottom-right-radius"),
						readRad("border-bottom-left-radius"),
					];
					return { rect: [r.left, r.top, r.width, r.height], bw, radii };
				};
				const describeEl = (el) => {
					if (!el) return null;
					return {
						tag: el.tagName.toLowerCase(),
						id: el.id || null,
					};
				};
				// Enumerate every frame in the top document, BFS.
				const frames = [];
				const queue = [{ doc: document, parent: 0 }];
				const docById = { 0: document };
				while (queue.length) {
					const { doc, parent } = queue.shift();
					const list = doc.querySelectorAll("iframe");
					for (const frame of list) {
						const id = frames.length + 1;
						const info = parseRect(frame);
						let scroll = null;
						let viewport = null;
						let status = "accessible";
						let childDoc = null;
						try {
							scroll = [
								frame.contentWindow.scrollX,
								frame.contentWindow.scrollY,
							];
							viewport = [
								frame.contentWindow.innerWidth,
								frame.contentWindow.innerHeight,
							];
							childDoc = frame.contentDocument;
						} catch (_) {
							status = "cross-origin";
						}
						frames.push({
							frameId: id,
							parent,
							rect: info.rect,
							borderWidths: info.bw,
							borderRadii: info.radii,
							status,
							scrollOffset: scroll,
							contentViewportSize: viewport,
							ownerTag: frame.tagName.toLowerCase(),
							ownerId: frame.id || null,
						});
						if (childDoc) {
							docById[id] = childDoc;
							queue.push({ doc: childDoc, parent: id });
						}
					}
				}
				// Recursively resolve each query point.
				const resolve = (x, y) => {
					const chain = [];
					let frameId = 0;
					let localX = x;
					let localY = y;
					for (let depth = 0; depth < 8; depth++) {
						const doc = docById[frameId];
						if (!doc) break;
						const el = doc.elementFromPoint(localX, localY);
						chain.push({ frameId, element: describeEl(el) });
						if (!el || el.tagName.toLowerCase() !== "iframe") break;
						let child = null;
						try {
							child = el.contentDocument;
						} catch (_) {
							child = null;
						}
						if (!child) break;
						// Find child frame id.
						const nextId = frames.find(
							(f) =>
								f.parent === frameId && f.ownerId === (el.id || null),
						)?.frameId;
						if (!nextId) break;
						const info = parseRect(el);
						const scroll =
							frames.find((f) => f.frameId === nextId)?.scrollOffset || [
								0, 0,
							];
						// Simple translate-only path (admission scope).
						localX = localX - info.rect[0] - info.bw[3] + scroll[0];
						localY = localY - info.rect[1] - info.bw[0] + scroll[1];
						frameId = nextId;
					}
					return chain;
				};
				const queries = points.map(([x, y]) => ({
					point: [x, y],
					chain: resolve(x, y),
				}));
				return { frames, queries };
			},
			{ points: c.points },
		);
		results.push({ name: c.name, observation });
	}
	writeFileSync(
		values.out ||
			new URL(
				"../crates/turbo-dom-layout/tests/fixtures/frame_hit_retarget_chrome158.json",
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
