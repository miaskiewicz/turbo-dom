import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";

const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out || !process.env.PLAYWRIGHT_CORE)
	throw new Error("Pass --chrome, --out, and PLAYWRIGHT_CORE");
const hash = (data) => createHash("sha256").update(data).digest("hex");
const executableSha256 = hash(readFileSync(values.chrome));
if (
	executableSha256 !==
	"61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
)
	throw new Error("Chrome pin mismatch");
const { chromium } = createRequire(import.meta.url)(
	process.env.PLAYWRIGHT_CORE,
);
const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
});
// Twelve straight-alpha RGBA8 inputs that stress Skia's premultiply / f32
// unpremultiply rounding. Each round-trip is: `putImageData` of the straight
// input (Chrome premultiplies on store via `SkMulDiv255Round`), then
// `getImageData` back (Chrome unpremultiplies in single precision, ties to
// even). The twelve cases cover the alpha edges (0, 1, 255), the half-ish
// tie band (a=127, 128), the maximum-amplification low alphas (a=1, a=5,
// a=13) and a handful of mixed mid-alpha channels. All pixels are 1x1 so
// the pure boundary — `unpremultiply(premultiply([r,g,b,a]))` — is the only
// code the fixture pins.
try {
	if (browser.version() !== "158.0.8127.88")
		throw new Error("Chrome version mismatch");
	const page = await browser.newPage({
		viewport: { width: 240, height: 160 },
		deviceScaleFactor: 1,
	});
	const cases = await page.evaluate(() => {
		const inputs = [
			{ id: "transparent-black", rgba: [0, 0, 0, 0] },
			{ id: "opaque-black", rgba: [0, 0, 0, 255] },
			{ id: "opaque-white", rgba: [255, 255, 255, 255] },
			{ id: "half-alpha-mid-channels", rgba: [128, 64, 200, 128] },
			{ id: "minimum-nonzero-alpha", rgba: [255, 0, 0, 1] },
			{ id: "tiny-alpha-tiny-channels", rgba: [1, 2, 3, 1] },
			{ id: "half-tie-band", rgba: [127, 127, 127, 127] },
			{ id: "asymmetric-mid-alpha", rgba: [200, 100, 50, 100] },
			{ id: "common-mid-alpha", rgba: [50, 100, 150, 128] },
			{ id: "dense-partial", rgba: [255, 128, 64, 192] },
			{ id: "mixed-low-alpha", rgba: [13, 77, 201, 77] },
			{ id: "amplified-low-alpha", rgba: [250, 125, 50, 5] },
		];
		const paint = (rgba) => {
			const canvas = document.createElement("canvas");
			canvas.width = 1;
			canvas.height = 1;
			const ctx = canvas.getContext("2d");
			const bytes = new Uint8ClampedArray(rgba);
			ctx.putImageData(new ImageData(bytes, 1, 1), 0, 0);
			return Array.from(ctx.getImageData(0, 0, 1, 1).data);
		};
		return inputs.map(({ id, rgba }) => ({
			id,
			input: rgba,
			output: paint(rgba),
		}));
	});
	writeFileSync(
		values.out,
		`${JSON.stringify(
			{
				browser: browser.version(),
				executableSha256,
				probeSha256: hash(readFileSync(new URL(import.meta.url))),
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
