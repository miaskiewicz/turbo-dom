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

// Tiny, deterministic SVGs used as CanvasImageSource (turbo-dom#673). Each
// positive case fills every pixel with a single solid colour so Chrome 158's
// draw and the shared rasterizer agree byte-for-byte. The negatives are the
// four `static-SVG contract` rejections our admission must enforce, without a
// pixel compare (Chrome happily draws them; our rasterizer does not).
const b64 = (s) => Buffer.from(s, "utf8").toString("base64");
const pct = (s) => encodeURIComponent(s);
const ns = "http://www.w3.org/2000/svg";
const xlink = "http://www.w3.org/1999/xlink";

const svgRect = (w, h, fill) =>
	`<svg xmlns='${ns}' width='${w}' height='${h}'><rect width='${w}' height='${h}' fill='${fill}'/></svg>`;
const svgViewBox = (w, h, vb, inner, fill) =>
	`<svg xmlns='${ns}' viewBox='${vb}' width='${w}' height='${h}'><rect width='${inner}' height='${inner}' fill='${fill}'/></svg>`;
const svgUse = (w, h, fill) =>
	`<svg xmlns='${ns}'><defs><rect id='r' width='${w}' height='${h}' fill='${fill}'/></defs><use href='#r'/></svg>`;

const cases = [
	{
		id: "plain_green_rect",
		admitted: true,
		uri: `data:image/svg+xml,${pct(svgRect(4, 4, "#008000"))}`,
	},
	{
		id: "base64_blue_rect",
		admitted: true,
		uri: `data:image/svg+xml;base64,${b64(svgRect(4, 4, "#0000ff"))}`,
	},
	{
		id: "viewbox_red_rect",
		admitted: true,
		uri: `data:image/svg+xml,${pct(svgViewBox(6, 6, "0 0 2 2", 2, "#ff0000"))}`,
	},
	{
		id: "local_use_fragment",
		admitted: true,
		uri: `data:image/svg+xml,${pct(
			`<svg xmlns='${ns}' width='5' height='5'><defs><rect id='r' width='5' height='5' fill='#808080'/></defs><use href='#r'/></svg>`,
		)}`,
	},
	{
		id: "script_svg",
		admitted: false,
		uri: `data:image/svg+xml,${pct(
			`<svg xmlns='${ns}' width='4' height='4'><script>void 0;</script><rect width='4' height='4' fill='#00ff00'/></svg>`,
		)}`,
	},
	{
		id: "animate_svg",
		admitted: false,
		uri: `data:image/svg+xml,${pct(
			`<svg xmlns='${ns}' width='4' height='4'><rect width='4' height='4' fill='#00ff00'><animate attributeName='fill' to='#ff0000'/></rect></svg>`,
		)}`,
	},
	{
		id: "foreign_object_svg",
		admitted: false,
		uri: `data:image/svg+xml,${pct(
			`<svg xmlns='${ns}' width='4' height='4'><foreignObject width='4' height='4'><div xmlns='http://www.w3.org/1999/xhtml'>x</div></foreignObject></svg>`,
		)}`,
	},
	{
		id: "external_href_svg",
		admitted: false,
		uri: `data:image/svg+xml,${pct(
			`<svg xmlns='${ns}' xmlns:xlink='${xlink}' width='4' height='4'><use xlink:href='http://example.com/icon.svg#x'/></svg>`,
		)}`,
	},
];

const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
});
try {
	const version = browser.version();
	if (version !== "158.0.8127.88") throw new Error("Chrome version mismatch");
	const context = await browser.newContext({
		viewport: { width: 400, height: 300 },
		deviceScaleFactor: 1,
	});
	const page = await context.newPage();
	await page.setContent(
		"<!doctype html><html><body><canvas id=c width=16 height=16></canvas></body></html>",
	);
	const recorded = [];
	for (const c of cases) {
		const result = await page.evaluate(async (src) => {
			const img = new Image();
			img.src = src;
			const loaded = await img
				.decode()
				.then(() => true)
				.catch(() => false);
			if (!loaded) return { loaded: false };
			const canvas = document.getElementById("c");
			canvas.width = img.naturalWidth;
			canvas.height = img.naturalHeight;
			const ctx = canvas.getContext("2d", {
				willReadFrequently: true,
				colorSpace: "srgb",
			});
			ctx.clearRect(0, 0, canvas.width, canvas.height);
			ctx.drawImage(img, 0, 0);
			const data = ctx.getImageData(0, 0, canvas.width, canvas.height).data;
			return {
				loaded: true,
				width: img.naturalWidth,
				height: img.naturalHeight,
				rgba: Array.from(data),
			};
		}, c.uri);
		recorded.push({
			id: c.id,
			admitted: c.admitted,
			uri: c.uri,
			loaded: result.loaded,
			width: result.width ?? null,
			height: result.height ?? null,
			rgba: result.rgba ?? null,
		});
	}
	writeFileSync(
		values.out,
		`${JSON.stringify(
			{
				browser: `Chrome/${version}`,
				executableSha256: executable,
				probeSha256: hash(readFileSync(new URL(import.meta.url))),
				specReference:
					"HTML spec 4.12.5 CanvasImageSource + Chrome 158 static-SVG admission",
				cases: recorded,
			},
			null,
			2,
		)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
