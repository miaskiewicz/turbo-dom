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
	args: [
		"--disable-gpu",
		"--disable-accelerated-2d-canvas",
		"--disable-skia-runtime-opts",
	],
});
// Canvas 2D `createConicGradient(startAngle, cx, cy)` (CSS Images 4 §3.5, HTML
// WHATWG canvas spec): a single angular interpolation across the stops; a point
// at polar angle `startAngle` from `(cx, cy)` sits at position 0 and the
// gradient wraps clockwise in device space (y grows downward). The raster
// matches Chrome 158 byte-for-byte by sampling the stops in the SAME premul
// sRGB space Chrome's canvas pipeline uses and storing the resulting bytes via
// the shared `round_half_away` → `unpremultiply` readback already pinned by
// `canvas-ops-chrome-control.mjs`. Twelve cases cover the stop shapes, the
// start-angle wrap, an off-centre centre, a `translate` that moves `(cx, cy)`
// in local space, a `scale` that leaves the gradient visually invariant (angle
// is in dest space so uniform scale cancels in `atan2`), a pixel-aligned path
// clip, and a wrap-equivalent large `startAngle`.
try {
	if (browser.version() !== "158.0.8127.88")
		throw new Error("Chrome version mismatch");
	const page = await browser.newPage({
		viewport: { width: 240, height: 160 },
		deviceScaleFactor: 1,
	});
	const cases = await page.evaluate(() => {
		const f = (x) => Math.fround(x);
		const definitions = [
			{
				id: "basic-2stop-origin",
				width: 60,
				height: 60,
				cx: 30,
				cy: 30,
				startAngle: 0,
				stops: [
					[0.0, "rgba(0,0,0,1)"],
					[1.0, "rgba(255,255,255,1)"],
				],
				transform: [1, 0, 0, 1, 0, 0],
				fill: { kind: "rect", rect: [0, 0, 60, 60] },
			},
			{
				id: "start-pi-over-4",
				width: 60,
				height: 60,
				cx: 30,
				cy: 30,
				startAngle: f(Math.PI / 4),
				stops: [
					[0.0, "rgba(0,0,0,1)"],
					[1.0, "rgba(255,255,255,1)"],
				],
				transform: [1, 0, 0, 1, 0, 0],
				fill: { kind: "rect", rect: [0, 0, 60, 60] },
			},
			{
				id: "midpoint-3stop",
				width: 60,
				height: 60,
				cx: 30,
				cy: 30,
				startAngle: 0,
				stops: [
					[0.0, "rgba(255,0,0,1)"],
					[0.5, "rgba(0,255,0,1)"],
					[1.0, "rgba(0,0,255,1)"],
				],
				transform: [1, 0, 0, 1, 0, 0],
				fill: { kind: "rect", rect: [0, 0, 60, 60] },
			},
			{
				id: "rainbow-5stop",
				width: 60,
				height: 60,
				cx: 30,
				cy: 30,
				startAngle: 0,
				stops: [
					[0.0, "rgba(255,0,0,1)"],
					[0.25, "rgba(255,255,0,1)"],
					[0.5, "rgba(0,255,0,1)"],
					[0.75, "rgba(0,0,255,1)"],
					[1.0, "rgba(255,0,255,1)"],
				],
				transform: [1, 0, 0, 1, 0, 0],
				fill: { kind: "rect", rect: [0, 0, 60, 60] },
			},
			{
				id: "alpha-2stop",
				width: 60,
				height: 60,
				cx: 30,
				cy: 30,
				startAngle: 0,
				stops: [
					[0.0, "rgba(255,0,0,0)"],
					[1.0, "rgba(255,0,0,1)"],
				],
				transform: [1, 0, 0, 1, 0, 0],
				fill: { kind: "rect", rect: [0, 0, 60, 60] },
			},
			{
				id: "center-offset",
				width: 60,
				height: 60,
				cx: 20,
				cy: 40,
				startAngle: 0,
				stops: [
					[0.0, "rgba(255,0,0,1)"],
					[0.5, "rgba(0,255,0,1)"],
					[1.0, "rgba(0,0,255,1)"],
				],
				transform: [1, 0, 0, 1, 0, 0],
				fill: { kind: "rect", rect: [0, 0, 60, 60] },
			},
			{
				id: "translate-10-10",
				width: 60,
				height: 60,
				cx: 20,
				cy: 20,
				startAngle: 0,
				stops: [
					[0.0, "rgba(255,0,0,1)"],
					[1.0, "rgba(0,0,255,1)"],
				],
				transform: [1, 0, 0, 1, 10, 10],
				fill: { kind: "rect", rect: [0, 0, 60, 60] },
			},
			{
				id: "scale-2",
				width: 60,
				height: 60,
				cx: 15,
				cy: 15,
				startAngle: 0,
				stops: [
					[0.0, "rgba(0,0,0,1)"],
					[1.0, "rgba(255,255,255,1)"],
				],
				transform: [2, 0, 0, 2, 0, 0],
				fill: { kind: "rect", rect: [0, 0, 60, 60] },
			},
			{
				id: "scale-3-translate",
				width: 60,
				height: 60,
				cx: 10,
				cy: 10,
				startAngle: 0,
				stops: [
					[0.0, "rgba(255,0,0,1)"],
					[0.5, "rgba(0,255,0,1)"],
					[1.0, "rgba(0,0,255,1)"],
				],
				transform: [3, 0, 0, 3, 0, 0],
				fill: { kind: "rect", rect: [0, 0, 60, 60] },
			},
			{
				id: "negative-start",
				width: 60,
				height: 60,
				cx: 30,
				cy: 30,
				startAngle: f(-Math.PI / 2),
				stops: [
					[0.0, "rgba(0,0,0,1)"],
					[1.0, "rgba(255,255,255,1)"],
				],
				transform: [1, 0, 0, 1, 0, 0],
				fill: { kind: "rect", rect: [0, 0, 60, 60] },
			},
			{
				id: "large-start",
				width: 60,
				height: 60,
				cx: 30,
				cy: 30,
				startAngle: f(3 * Math.PI),
				stops: [
					[0.0, "rgba(255,0,0,1)"],
					[1.0, "rgba(0,0,255,1)"],
				],
				transform: [1, 0, 0, 1, 0, 0],
				fill: { kind: "rect", rect: [0, 0, 60, 60] },
			},
			{
				id: "path-clip-pixel-aligned",
				width: 60,
				height: 60,
				cx: 30,
				cy: 30,
				startAngle: 0,
				stops: [
					[0.0, "rgba(255,255,0,1)"],
					[0.5, "rgba(0,255,255,1)"],
					[1.0, "rgba(255,0,255,1)"],
				],
				transform: [1, 0, 0, 1, 0, 0],
				fill: { kind: "path-rect", rect: [10, 10, 40, 40] },
			},
		];
		const render = (shape) => {
			const target = document.createElement("canvas");
			target.width = shape.width;
			target.height = shape.height;
			const ctx = target.getContext("2d");
			// A transparent-black start matches `Pixmap::new`, so the clipped case
			// outside the path stays [0,0,0,0] the same way the Rust painter does.
			ctx.clearRect(0, 0, shape.width, shape.height);
			ctx.setTransform(...shape.transform);
			const gradient = ctx.createConicGradient(
				shape.startAngle,
				shape.cx,
				shape.cy,
			);
			for (const [pos, color] of shape.stops) gradient.addColorStop(pos, color);
			ctx.fillStyle = gradient;
			if (shape.fill.kind === "rect") {
				const [x, y, w, h] = shape.fill.rect;
				ctx.fillRect(x, y, w, h);
			} else if (shape.fill.kind === "path-rect") {
				const [x, y, w, h] = shape.fill.rect;
				const path = new Path2D();
				path.rect(x, y, w, h);
				ctx.fill(path);
			}
			return {
				id: shape.id,
				width: shape.width,
				height: shape.height,
				cx: shape.cx,
				cy: shape.cy,
				startAngle: shape.startAngle,
				stops: shape.stops,
				transform: shape.transform,
				fill: shape.fill,
				rgba: Array.from(
					ctx.getImageData(0, 0, shape.width, shape.height).data,
				),
			};
		};
		return definitions.map(render);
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
