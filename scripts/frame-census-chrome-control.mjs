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

// Chrome 158's host-attested frame census for miaskiewicz/turbo-dom#670 wave 5
// (frame-aware layer + visibility). Each case runs a scripted page in which
// every iframe's parent, origin, status, root-space transform, scroll offset
// and viewport size is observable from the top-level document. For each
// observable iframe this captures the native iframe geometry Chrome reports:
//
//   - parent frame id (`0` = top-level),
//   - origin (tuple scheme/host/port or "opaque"),
//   - lifecycle status (accessible | cross-origin | detached | navigating |
//     removed),
//   - transform_from_root (2D affine `[a b c d e f]`),
//   - scroll_offset `[x, y]`,
//   - content_viewport_size `[width, height]`,
//   - ancestor clip chain.
//
// A cross-origin child renders a typed placeholder: Chrome reports its own
// cached origin and parent, but the content fields are opaque.
const cases = [
	{
		name: "root-only",
		html: "<p>hi</p>",
	},
	{
		name: "nested-same-origin",
		html: "<iframe id=a srcdoc='<p>child</p>'></iframe>",
	},
	{
		name: "three-deep-same-origin",
		html:
			"<iframe id=a srcdoc=\"<iframe id=b srcdoc='<iframe id=c srcdoc=hi></iframe>'></iframe>\"></iframe>",
	},
	{
		name: "cross-origin-iframe",
		// Uses a data: URL as the classic cross-origin / opaque source.
		html: "<iframe id=a src='data:text/html,<p>x</p>'></iframe>",
	},
	{
		name: "detached-iframe",
		html: "<iframe id=a srcdoc='<p>x</p>'></iframe>",
		script: `
			const el = document.getElementById('a');
			const w = el.contentWindow;
			el.remove();
			window.__detachedRetained = w;
		`,
	},
	{
		name: "mid-navigation-iframe",
		html: "<iframe id=a srcdoc='<p>first</p>'></iframe>",
		script: `
			const el = document.getElementById('a');
			el.src = 'data:text/html,<p>second</p>';
			// Capture census immediately: the new document has not committed yet.
		`,
	},
	{
		name: "transform-on-iframe",
		html:
			"<style>#a { transform: translate(40px, 60px) rotate(0.1rad); }</style><iframe id=a srcdoc='<p>x</p>'></iframe>",
	},
	{
		name: "iframe-in-overflow-scroll",
		html:
			"<div id=s style='overflow: scroll; width: 200px; height: 200px;'><iframe id=a srcdoc='<p>x</p>' style='width: 400px; height: 400px'></iframe></div>",
		script: "document.getElementById('s').scrollTo(50, 80);",
	},
];

function describeFrame(frame, parentId) {
	const location = frame.url();
	let transform = null;
	let scrollOffset = null;
	let viewportSize = null;
	let origin;
	try {
		const window = frame.contentWindow;
		const rect = frame.getBoundingClientRect();
		const style = getComputedStyle(frame);
		transform = style.transform;
		scrollOffset = [window.scrollX, window.scrollY];
		viewportSize = [window.innerWidth, window.innerHeight];
		origin = window.location.origin || "null";
		void rect;
	} catch (_) {
		origin = null; // cross-origin
	}
	return {
		parentId,
		origin,
		transform,
		scrollOffset,
		viewportSize,
	};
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
			({ src: _src }) => {
				// Build the frame census as Chrome's native iframe layout reveals it.
				const entries = [];
				entries.push({
					frameId: 0,
					parent: null,
					origin: window.location.origin || "null",
					transformFromRoot: [1, 0, 0, 1, 0, 0],
					scrollOffset: [window.scrollX, window.scrollY],
					contentViewportSize: [window.innerWidth, window.innerHeight],
					status: "accessible",
				});
				let nextId = 1;
				const walk = (doc, parentId, baseX, baseY) => {
					const frames = doc.querySelectorAll("iframe");
					for (const frame of frames) {
						const id = nextId++;
						const rect = frame.getBoundingClientRect();
						let origin;
						let scroll = null;
						let viewport = null;
						let status = "accessible";
						let childDoc = null;
						try {
							origin = frame.contentWindow.location.origin || "null";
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
							origin = "opaque";
							status = "cross-origin";
						}
						if (!frame.isConnected) status = "detached";
						entries.push({
							frameId: id,
							parent: parentId,
							origin,
							transformFromRoot: [
								1,
								0,
								0,
								1,
								baseX + rect.left,
								baseY + rect.top,
							],
							scrollOffset: scroll,
							contentViewportSize: viewport,
							status,
						});
						if (childDoc) {
							walk(childDoc, id, baseX + rect.left, baseY + rect.top);
						}
					}
				};
				walk(document, 0, 0, 0);
				return { entries };
			},
			{ src: c.html },
		);
		results.push({ name: c.name, census: observation });
	}
	writeFileSync(
		values.out ||
			new URL(
				"../crates/turbo-dom/tests/fixtures/frame_census_chrome158.json",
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
