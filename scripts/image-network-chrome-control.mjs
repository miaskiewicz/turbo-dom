import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";

const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out) throw new Error("Pass --chrome and --out");
const hash = (data) => createHash("sha256").update(data).digest("hex");
const executable = hash(readFileSync(values.chrome));
if (
	executable !==
	"61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
)
	throw new Error("Chrome pin mismatch");
const { chromium } = createRequire(import.meta.url)(
	process.env.PLAYWRIGHT_CORE,
);

// Chrome 158 parity for the network image loader + responsive candidate
// selection + event delivery (miaskiewicz/turbo-dom#673 network wave).
// Chrome's `<img>` loader:
//   - follows up to 20 redirects (then errors),
//   - picks the `srcset` candidate matching the current DPR + resolved
//     `sizes`,
//   - fires `load` / `error` / `abort` on the owning `<img>`.
// The engine's in-repo stub mirrors this contract synchronously; this
// probe records Chrome 158's ground-truth values for every case so the
// `image_network_chrome.rs` integration test can gate against them.

const ns = "http://www.w3.org/2000/svg";

// 1x1 opaque green PNG (matches the Rust-side fixture bytes).
const pngGreen1x1 = Buffer.from([
	0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49,
	0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02,
	0x00, 0x00, 0x00, 0x90, 0x77, 0x53, 0xde, 0x00, 0x00, 0x00, 0x0c, 0x49, 0x44,
	0x41, 0x54, 0x78, 0xda, 0x63, 0x60, 0x68, 0x60, 0x00, 0x00, 0x01, 0x04, 0x00,
	0x81, 0x4e, 0x0b, 0x14, 0x09, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44,
	0xae, 0x42, 0x60, 0x82,
]);

const svgBlueRect = `<svg xmlns='${ns}' width='4' height='4'><rect width='4' height='4' fill='#0000ff'/></svg>`;

const cases = [
	{
		id: "plain-src-png",
		routes: { "/a.png": { status: 200, mime: "image/png", body: pngGreen1x1 } },
		html: `<img id=t src="/a.png">`,
		dpr: 1,
		viewport: { width: 1024, height: 768 },
		expect: { event: "load", finalPath: "/a.png" },
	},
	{
		id: "301-redirect-one-hop",
		routes: {
			"/legacy.png": { status: 301, location: "/a.png" },
			"/a.png": { status: 200, mime: "image/png", body: pngGreen1x1 },
		},
		html: `<img id=t src="/legacy.png">`,
		dpr: 1,
		viewport: { width: 1024, height: 768 },
		expect: { event: "load", finalPath: "/a.png", redirects: 1 },
	},
	{
		id: "ten-hop-redirect-chain",
		routes: (() => {
			const r = {};
			for (let i = 0; i < 10; i++)
				r[`/hop${i}`] = { status: 302, location: `/hop${i + 1}` };
			r["/hop10"] = { status: 302, location: "/a.png" };
			r["/a.png"] = { status: 200, mime: "image/png", body: pngGreen1x1 };
			return r;
		})(),
		html: `<img id=t src="/hop0">`,
		dpr: 1,
		viewport: { width: 1024, height: 768 },
		expect: { event: "load", finalPath: "/a.png", redirects: 11 },
	},
	{
		id: "twenty-one-hop-exceeds-cap",
		routes: (() => {
			const r = {};
			for (let i = 0; i <= 21; i++)
				r[`/hop${i}`] = { status: 302, location: `/hop${i + 1}` };
			return r;
		})(),
		html: `<img id=t src="/hop0">`,
		dpr: 1,
		viewport: { width: 1024, height: 768 },
		expect: { event: "error" },
	},
	{
		id: "density-srcset-dpr2-picks-2x",
		routes: {
			"/small.png": { status: 200, mime: "image/png", body: pngGreen1x1 },
			"/large.png": { status: 200, mime: "image/png", body: pngGreen1x1 },
		},
		html: `<img id=t srcset="/small.png 1x, /large.png 2x">`,
		dpr: 2,
		viewport: { width: 1024, height: 768 },
		expect: { event: "load", finalPath: "/large.png" },
	},
	{
		id: "width-srcset-sizes-wide-picks-800w",
		routes: {
			"/small.png": { status: 200, mime: "image/png", body: pngGreen1x1 },
			"/large.png": { status: 200, mime: "image/png", body: pngGreen1x1 },
		},
		html: `<img id=t srcset="/small.png 400w, /large.png 800w" sizes="(min-width: 600px) 800px, 400px">`,
		dpr: 1,
		viewport: { width: 1024, height: 768 },
		expect: { event: "load", finalPath: "/large.png" },
	},
	{
		id: "width-srcset-sizes-narrow-picks-400w",
		routes: {
			"/small.png": { status: 200, mime: "image/png", body: pngGreen1x1 },
			"/large.png": { status: 200, mime: "image/png", body: pngGreen1x1 },
		},
		html: `<img id=t srcset="/small.png 400w, /large.png 800w" sizes="(min-width: 600px) 800px, 400px">`,
		dpr: 1,
		viewport: { width: 480, height: 768 },
		expect: { event: "load", finalPath: "/small.png" },
	},
	{
		id: "four-oh-four-fires-error",
		routes: {
			"/missing.png": {
				status: 404,
				mime: "text/plain",
				body: Buffer.from("not found"),
			},
		},
		html: `<img id=t src="/missing.png">`,
		dpr: 1,
		viewport: { width: 1024, height: 768 },
		expect: { event: "error" },
	},
	{
		id: "svg-source-loads",
		routes: {
			"/vector.svg": {
				status: 200,
				mime: "image/svg+xml",
				body: Buffer.from(svgBlueRect),
			},
		},
		html: `<img id=t src="/vector.svg">`,
		dpr: 1,
		viewport: { width: 1024, height: 768 },
		expect: { event: "load", finalPath: "/vector.svg" },
	},
	{
		id: "image-bitmap-from-url-png",
		routes: { "/a.png": { status: 200, mime: "image/png", body: pngGreen1x1 } },
		html: `<img id=t src="/a.png">`,
		dpr: 1,
		viewport: { width: 1024, height: 768 },
		useImageBitmap: true,
		expect: { event: "load", finalPath: "/a.png" },
	},
];

// Minimal in-process HTTP server. Serves per-case routes + the test HTML
// at `/__page`, and records every request so the probe can confirm the
// full redirect chain.
async function withServer(routes, pageHtml, run) {
	const http = await import("node:http");
	const requests = [];
	const server = http.createServer((req, res) => {
		requests.push(req.url);
		if (req.url === "/__page") {
			res
				.writeHead(200, { "Content-Type": "text/html; charset=utf-8" })
				.end(pageHtml);
			return;
		}
		const entry = routes[req.url];
		if (!entry) {
			res.writeHead(404).end();
			return;
		}
		if (entry.location) {
			res.writeHead(entry.status, { Location: entry.location }).end();
			return;
		}
		res.writeHead(entry.status, { "Content-Type": entry.mime }).end(entry.body);
	});
	await new Promise((r) => server.listen(0, r));
	const port = server.address().port;
	try {
		return await run(port, requests);
	} finally {
		server.close();
	}
}

const browser = await chromium.launch({ executablePath: values.chrome });
if (browser.version() !== "158.0.8127.88")
	throw new Error("Chrome version mismatch");

const results = [];
for (const spec of cases) {
	const pageHtml = spec.useImageBitmap
		? `<!doctype html><meta charset=utf-8><body><script>
(async () => {
	window.__event = null;
	window.__final = null;
	try {
		const r = await fetch('/a.png');
		const blob = await r.blob();
		const bitmap = await createImageBitmap(blob);
		bitmap.close();
		window.__event = 'load';
		window.__final = '/a.png';
	} catch (e) {
		window.__event = 'error';
	}
})();
</script></body>`
		: `<!doctype html><meta charset=utf-8><body>${spec.html}<script>
const img = document.getElementById('t');
window.__event = null;
window.__final = null;
img.addEventListener('load', () => { window.__event = 'load'; window.__final = img.currentSrc; });
img.addEventListener('error', () => { window.__event = 'error'; });
img.addEventListener('abort', () => { window.__event = 'abort'; });
</script></body>`;
	const { port, requests, event, finalPath } = await withServer(
		spec.routes,
		pageHtml,
		async (port, requests) => {
			const ctx = await browser.newContext({
				viewport: spec.viewport,
				deviceScaleFactor: spec.dpr,
			});
			const page = await ctx.newPage();
			await page.goto(`http://127.0.0.1:${port}/__page`);
			await page
				.waitForFunction(() => window.__event !== null, null, {
					timeout: 2000,
				})
				.catch(() => {});
			const event = await page.evaluate(() => window.__event);
			const final = await page.evaluate(() => window.__final);
			await ctx.close();
			return { port, requests, event, finalPath: final };
		},
	);
	const trimmed =
		finalPath && finalPath.startsWith(`http://127.0.0.1:${port}`)
			? finalPath.slice(`http://127.0.0.1:${port}`.length)
			: finalPath;
	const imageRequests = requests.filter((r) => r !== "/__page");
	results.push({
		id: spec.id,
		event,
		finalPath: trimmed,
		requests: imageRequests,
	});
}

await browser.close();

writeFileSync(
	values.out,
	`${JSON.stringify(
		{
			chrome: "158.0.8127.88",
			executable_sha256: executable,
			probe_sha256: hash(readFileSync(new URL(import.meta.url))),
			cases: results,
		},
		null,
		2,
	)}\n`,
);
