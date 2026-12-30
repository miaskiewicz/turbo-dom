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
// The 26 canvas-spec values of `ctx.globalCompositeOperation` — the 11
// Porter-Duff ops (source-over, destination-over, source-in, destination-in,
// source-out, destination-out, source-atop, destination-atop, xor,
// lighter, copy), the 10 separable blend modes (multiply, screen, overlay,
// darken, lighten, color-dodge, color-burn, hard-light, soft-light,
// difference, exclusion) and the four non-separable blends (hue,
// saturation, color, luminosity). WHATWG canvas drops unknown values on
// the setter, so `plus-lighter` (CSS Compositing 2 only) stays in the
// pure `CompositeOp` enum but has no canvas counterpart to pin against.
// Each op captures three overlaps on its own 1x1 canvas (the Porter-Duff
// "in" / "out" / "atop" / "copy" family paints every pixel the source
// does not cover with a transparent source term, so one shared canvas
// with per-column fillRects would wipe the other columns). Pair 0: opaque
// source over opaque destination (premul = straight; no `U8_FROM_FLOAT`
// tie). Pair 1: opaque source over a fully transparent destination.
// Pair 2: fully transparent source over an opaque destination. Every
// pixel keeps one of its two alphas at `0` or `255`, so Skia's premul
// store is identity and the pure composite pins byte-exact.
try {
	if (browser.version() !== "158.0.8127.88")
		throw new Error("Chrome version mismatch");
	const page = await browser.newPage({
		viewport: { width: 240, height: 160 },
		deviceScaleFactor: 1,
	});
	const cases = await page.evaluate(() => {
		const ops = [
			"source-over",
			"destination-over",
			"source-in",
			"destination-in",
			"source-out",
			"destination-out",
			"source-atop",
			"destination-atop",
			"xor",
			"lighter",
			"copy",
			"multiply",
			"screen",
			"overlay",
			"darken",
			"lighten",
			"color-dodge",
			"color-burn",
			"hard-light",
			"soft-light",
			"difference",
			"exclusion",
			"hue",
			"saturation",
			"color",
			"luminosity",
		];
		const pairs = [
			{ src: [40, 200, 90, 255], dst: [220, 80, 180, 255] },
			{ src: [40, 200, 90, 255], dst: [0, 0, 0, 0] },
			{ src: [0, 0, 0, 0], dst: [220, 80, 180, 255] },
		];
		const paint = (op, pair) => {
			const canvas = document.createElement("canvas");
			canvas.width = 1;
			canvas.height = 1;
			const ctx = canvas.getContext("2d");
			const [dr, dg, db, da] = pair.dst;
			ctx.globalCompositeOperation = "source-over";
			ctx.fillStyle = `rgba(${dr}, ${dg}, ${db}, ${da / 255})`;
			ctx.fillRect(0, 0, 1, 1);
			const [sr, sg, sb, sa] = pair.src;
			ctx.globalCompositeOperation = op;
			ctx.fillStyle = `rgba(${sr}, ${sg}, ${sb}, ${sa / 255})`;
			ctx.fillRect(0, 0, 1, 1);
			return Array.from(ctx.getImageData(0, 0, 1, 1).data);
		};
		const rows = [];
		for (const op of ops) {
			rows.push({
				op,
				pairs,
				rgba: pairs.flatMap((pair) => paint(op, pair)),
			});
		}
		return rows;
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
