import { createHash } from "node:crypto";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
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
const here = dirname(fileURLToPath(import.meta.url));
const repo = resolve(here, "..");
const dir = join(
	repo,
	"crates/turbo-dom-layout/tests/fixtures/images/png_apng",
);
const files = readdirSync(dir)
	.filter((f) => f.endsWith(".png"))
	.sort();
const sources = files.map((f) => {
	const bytes = readFileSync(join(dir, f));
	return {
		id: f.replace(/\.png$/, ""),
		file: `images/png_apng/${f}`,
		src: `data:image/png;base64,${bytes.toString("base64")}`,
		sha256: hash(bytes),
	};
});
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
		"<!doctype html><html><body><canvas id=c></canvas></body></html>",
	);
	const cases = [];
	for (const s of sources) {
		// `drawImage(HTMLImageElement, …)` in Chrome always samples the image's
		// default (first) frame for animated PNGs (Blink's HTMLImageElement
		// hands drawImage `imageForDefaultFrame()`), so the probe captures
		// only the default-frame RGBA. The frame-by-frame compositor is
		// tested on the Rust side against the APNG spec with the png crate
		// as the subframe oracle; Chrome backs the frame-0 pixels and the
		// admission bit.
		const result = await page.evaluate(async (src) => {
			const img = new Image();
			img.src = src;
			const loaded = await img
				.decode()
				.then(() => true)
				.catch(() => false);
			if (!loaded) return { loaded: false };
			const c = document.getElementById("c");
			c.width = img.naturalWidth;
			c.height = img.naturalHeight;
			const ctx = c.getContext("2d", {
				willReadFrequently: true,
				colorSpace: "srgb",
			});
			ctx.clearRect(0, 0, c.width, c.height);
			ctx.drawImage(img, 0, 0);
			const frame0 = Array.from(ctx.getImageData(0, 0, c.width, c.height).data);
			return {
				loaded: true,
				width: img.naturalWidth,
				height: img.naturalHeight,
				frame0,
			};
		}, s.src);
		cases.push({
			id: s.id,
			file: s.file,
			sha256: s.sha256,
			loaded: result.loaded,
			width: result.width ?? null,
			height: result.height ?? null,
			frame0: result.frame0 ?? null,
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
					"APNG 1.0 (ISO 15948 \u00a712) + Chrome 158 CanvasImageSource",
				cases,
			},
			null,
			2,
		)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
