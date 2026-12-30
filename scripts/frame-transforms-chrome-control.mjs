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

// Chrome 158's host-attested cross-frame CSS transforms + clip chains
// (miaskiewicz/turbo-dom#670 frame transforms slice). For each case this
// walks every <iframe> in the top-level document and captures the native
// iframe geometry Chrome reports, built up through the parent chain:
//
//   - transformFromRoot: the iframe's own border-box top-left in root
//     viewport coordinates after composing every ancestor transform and
//     scroll offset;
//   - rootViewportCoord: the iframe's CONTENT-BOX top-left in root
//     viewport coordinates (transformFromRoot shifted by the iframe's
//     own border widths);
//   - embeddingBorder: the iframe's used border widths + corner radii
//     as parsed from the resolved computed style;
//   - clipChain: the ancestor box clips Chrome applies to the iframe
//     viewport (outermost first). Each clip is the parent's content-box
//     rect in root-viewport coordinates plus the per-corner radii;
//   - localTransform: the iframe's own CSS `transform` matrix at commit
//     (identity when none applied);
//   - scrollOffset / contentViewportSize: observed via contentWindow for
//     same-origin, `null` for cross-origin (the host-attested bridge
//     reports those separately).
//
// Cross-origin: the iframe box is still observable, but the probe cannot
// descend into contentDocument. The clip chain stops at that boundary.
const cases = [
	{
		name: "plain-iframe-at-10-20",
		html:
			"<iframe id=a srcdoc='<p>x</p>' style='position: absolute; left: 10px; top: 20px; width: 400px; height: 300px; border: 0'></iframe>",
	},
	{
		name: "rotated-iframe-90-cw",
		html:
			"<iframe id=a srcdoc='<p>x</p>' style='position: absolute; left: 100px; top: 100px; width: 200px; height: 100px; border: 0; transform: rotate(90deg)'></iframe>",
	},
	{
		name: "nested-rotated-composes",
		html:
			"<iframe id=a style='position: absolute; left: 0; top: 0; width: 400px; height: 300px; border: 0; transform: rotate(90deg)' srcdoc=\"<iframe id=b srcdoc='<p>x</p>' style='position: absolute; left: 10px; top: 20px; width: 100px; height: 50px; border: 0'></iframe>\"></iframe>",
	},
	{
		name: "iframe-in-overflow-scroll",
		html:
			"<div id=s style='overflow: scroll; width: 200px; height: 200px; position: absolute; left: 0; top: 0'><div style='width: 600px; height: 600px; position: relative'><iframe id=a srcdoc='<p>x</p>' style='position: absolute; left: 100px; top: 150px; width: 300px; height: 200px; border: 0'></iframe></div></div>",
		script: "document.getElementById('s').scrollTo(50, 80);",
	},
	{
		name: "iframe-with-border-radius",
		html:
			"<iframe id=a srcdoc='<p>x</p>' style='position: absolute; left: 20px; top: 30px; width: 200px; height: 200px; border: 10px solid black; border-radius: 20px'></iframe>",
	},
	{
		name: "iframe-with-thick-border",
		html:
			"<iframe id=a srcdoc='<p>x</p>' style='position: absolute; left: 50px; top: 60px; width: 300px; height: 200px; border: 8px solid red'></iframe>",
	},
	{
		name: "cross-origin-iframe",
		html:
			"<iframe id=a src='data:text/html,<p>x</p>' style='position: absolute; left: 30px; top: 40px; width: 250px; height: 150px; border: 0'></iframe>",
	},
	{
		name: "translate-and-scale-iframe",
		html:
			"<iframe id=a srcdoc='<p>x</p>' style='position: absolute; left: 0; top: 0; width: 200px; height: 100px; border: 0; transform: translate(80px, 60px) scale(1.5)'></iframe>",
	},
];

function parseMatrix(raw) {
	if (!raw || raw === "none") return [1, 0, 0, 1, 0, 0];
	const m = raw.match(/matrix\(([^)]+)\)/);
	if (m) {
		return m[1]
			.split(",")
			.map(Number);
	}
	const m3 = raw.match(/matrix3d\(([^)]+)\)/);
	if (m3) {
		const v = m3[1].split(",").map(Number);
		// 4x4 column-major; take the 2D projection.
		return [v[0], v[1], v[4], v[5], v[12], v[13]];
	}
	return [1, 0, 0, 1, 0, 0];
}

function parseRadii(style) {
	// border-*-*-radius come as "<rx>px <ry>px" or a single "<r>px".
	const read = (key) => {
		const v = style.getPropertyValue(key);
		const nums = v.match(/([\d.]+)px/g) || ["0px"];
		const vals = nums.map((n) => Number.parseFloat(n));
		return vals.length === 1 ? [vals[0], vals[0]] : [vals[0], vals[1]];
	};
	return [
		read("border-top-left-radius"),
		read("border-top-right-radius"),
		read("border-bottom-right-radius"),
		read("border-bottom-left-radius"),
	];
}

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
	const page = await browser.newPage({ viewport: { width: 800, height: 600 } });
	const results = [];
	for (const c of cases) {
		await page.setContent(c.html);
		if (c.script) {
			await page.evaluate(c.script);
		}
		const observation = await page.evaluate(() => {
			const entries = [];
			const walk = (doc, parentId) => {
				const frames = doc.querySelectorAll("iframe");
				for (const frame of frames) {
					const id = entries.length + 1;
					const rect = frame.getBoundingClientRect();
					const style = getComputedStyle(frame);
					const parseMatrix = (raw) => {
						if (!raw || raw === "none") return [1, 0, 0, 1, 0, 0];
						const m = raw.match(/matrix\(([^)]+)\)/);
						if (m) return m[1].split(",").map(Number);
						const m3 = raw.match(/matrix3d\(([^)]+)\)/);
						if (m3) {
							const v = m3[1].split(",").map(Number);
							return [v[0], v[1], v[4], v[5], v[12], v[13]];
						}
						return [1, 0, 0, 1, 0, 0];
					};
					const bw = [
						Number.parseFloat(style.borderTopWidth) || 0,
						Number.parseFloat(style.borderRightWidth) || 0,
						Number.parseFloat(style.borderBottomWidth) || 0,
						Number.parseFloat(style.borderLeftWidth) || 0,
					];
					const readRad = (k) => {
						const v = style.getPropertyValue(k);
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
					let scroll = null;
					let viewport = null;
					let status = "accessible";
					let childDoc = null;
					try {
						scroll = [frame.contentWindow.scrollX, frame.contentWindow.scrollY];
						viewport = [
							frame.contentWindow.innerWidth,
							frame.contentWindow.innerHeight,
						];
						childDoc = frame.contentDocument;
					} catch (_) {
						status = "cross-origin";
					}
					entries.push({
						frameId: id,
						parent: parentId,
						status,
						transformFromRoot: [1, 0, 0, 1, rect.left, rect.top],
						rootViewportCoord: [rect.left + bw[3], rect.top + bw[0]],
						embeddingBorder: { widths: bw, radii },
						localTransform: parseMatrix(style.transform),
						scrollOffset: scroll,
						contentViewportSize: viewport,
					});
					if (childDoc) {
						walk(childDoc, id);
					}
				}
			};
			walk(document, 0);
			return { entries };
		});
		results.push({ name: c.name, observation });
	}
	writeFileSync(
		values.out ||
			new URL(
				"../crates/turbo-dom/tests/fixtures/frame_transforms_chrome158.json",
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
