// Capture Chrome 158's `DOMMatrix.inverse()` and the CSS Transforms 1 §B.2
// 2D unmatrix decomposition (as implemented in Blink's
// `TransformationMatrix::Decompose2D`) over a fixed set of 2D affines
// (turbo-dom#667). Each case names a 2D affine `[a, b, c, d, e, f]`; the
// probe builds a `DOMMatrixReadOnly` from it, reads `.inverse()` and runs
// the §B.2 algorithm in the page realm so the recorded doubles come out of
// Chrome's own JavaScript engine (V8). The recorded JSON is what
// `turbo-dom-layout`'s `LayoutSnapshot::svg_matrix_inverse` /
// `svg_matrix_decompose` must reproduce to Blink's documented 1e-9
// precision.
//
// Usage: CHROME_EXECUTABLE=… PLAYWRIGHT_CORE=… \
//   scripts/agent/record-chrome-control.sh svg-matrix-ops <out.json>
import { writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";

const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out || !process.env.PLAYWRIGHT_CORE)
	throw new Error("--chrome, --out and PLAYWRIGHT_CORE are required");

const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_CORE);

const COS30 = Math.cos((30 * Math.PI) / 180);
const SIN30 = Math.sin((30 * Math.PI) / 180);
const TAN30 = Math.tan((30 * Math.PI) / 180);

function compose(matrices) {
	let a = 1;
	let b = 0;
	let c = 0;
	let d = 1;
	let e = 0;
	let f = 0;
	for (const m of matrices) {
		const [a2, b2, c2, d2, e2, f2] = m;
		const na = a * a2 + c * b2;
		const nb = b * a2 + d * b2;
		const nc = a * c2 + c * d2;
		const nd = b * c2 + d * d2;
		const ne = a * e2 + c * f2 + e;
		const nf = b * e2 + d * f2 + f;
		a = na;
		b = nb;
		c = nc;
		d = nd;
		e = ne;
		f = nf;
	}
	return [a, b, c, d, e, f];
}

const COMBINED = compose([
	[1, 0, 0, 1, 10, 20],
	[Math.cos(Math.PI / 4), Math.sin(Math.PI / 4), -Math.sin(Math.PI / 4), Math.cos(Math.PI / 4), 0, 0],
	[2, 0, 0, 3, 0, 0],
]);

const ROT_SKEW = compose([
	[COS30, SIN30, -SIN30, COS30, 0, 0],
	[1, 0, Math.tan((20 * Math.PI) / 180), 1, 0, 0],
]);

const CASES = [
	{ name: "identity", input: [1, 0, 0, 1, 0, 0] },
	{ name: "pure_translate", input: [1, 0, 0, 1, 50, 100] },
	{ name: "pure_rotate_30", input: [COS30, SIN30, -SIN30, COS30, 0, 0] },
	{ name: "pure_rotate_90", input: [0, 1, -1, 0, 0, 0] },
	{ name: "pure_scale_nonuniform", input: [2, 0, 0, 3, 0, 0] },
	{ name: "pure_scale_uniform", input: [2, 0, 0, 2, 0, 0] },
	{ name: "reflect_x", input: [-1, 0, 0, 1, 0, 0] },
	{ name: "skew_x_30", input: [1, 0, TAN30, 1, 0, 0] },
	{ name: "translate_rotate_scale", input: COMBINED },
	{ name: "rotate30_skewx20", input: ROT_SKEW },
	{ name: "singular_zero_det", input: [1, 1, 1, 1, 0, 0] },
	{ name: "near_singular", input: [1, 0, 0, 1e-10, 0, 0] },
];

const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args: ["--use-mock-keychain", "--password-store=basic"],
});
try {
	const page = await browser.newPage();
	await page.setContent("<!doctype html><body></body>");
	const captured = await page.evaluate((cases) => {
		// CSS Transforms 1 §B.2 2D unmatrix (Blink's Decompose2D).
		function decompose2D(m) {
			const [a, b, c, d, e, f] = m;
			let row0x = a;
			let row0y = b;
			let row1x = c;
			let row1y = d;
			const tx = e;
			const ty = f;
			let scaleX = Math.sqrt(a * a + b * b);
			if (scaleX !== 0) {
				row0x /= scaleX;
				row0y /= scaleX;
			}
			let shear = row0x * c + row0y * d;
			row1x -= shear * row0x;
			row1y -= shear * row0y;
			let scaleY = Math.sqrt(row1x * row1x + row1y * row1y);
			if (scaleY !== 0) {
				row1x /= scaleY;
				row1y /= scaleY;
				shear /= scaleY;
			}
			if (row0x * row1y - row0y * row1x < 0) {
				if (row0x < row1y) {
					scaleX = -scaleX;
					row0x = -row0x;
					row0y = -row0y;
				} else {
					scaleY = -scaleY;
					row1x = -row1x;
					row1y = -row1y;
				}
			}
			const rotate = Math.atan2(row0y, row0x) * (180 / Math.PI);
			const skewX = Math.atan(shear) * (180 / Math.PI);
			return { tx, ty, rotate_deg: rotate, scale_x: scaleX, scale_y: scaleY, skew_x_deg: skewX };
		}
		function tryInverse(m) {
			const [a, b, c, d, e, f] = m;
			const det = a * d - b * c;
			if (Math.abs(det) < 1e-12) return null;
			const native = new DOMMatrixReadOnly([a, b, c, d, e, f]).inverse();
			return [native.a, native.b, native.c, native.d, native.e, native.f];
		}
		const out = [];
		for (const spec of cases) {
			out.push({
				name: spec.name,
				input: spec.input,
				expected_inverse: tryInverse(spec.input),
				expected_decompose: decompose2D(spec.input),
			});
		}
		return out;
	}, CASES);
	writeFileSync(
		values.out,
		`${JSON.stringify(
			{
				about:
					"Chrome 158 parity cases for `LayoutSnapshot::svg_matrix_inverse` and `svg_matrix_decompose` (turbo-dom#667). Each case names a 2D affine `[a, b, c, d, e, f]`; `expected_inverse` is Chrome's `DOMMatrix.inverse()` (null when |det| < 1e-12, matching the task's singular rejection threshold), and `expected_decompose` applies the CSS Transforms 1 §B.2 2D unmatrix algorithm as implemented in Blink's `TransformationMatrix::Decompose2D`.",
				browser: browser.version(),
				generatedBy: "scripts/svg-matrix-ops-chrome-control.mjs",
				capturedAt: new Date().toISOString().slice(0, 10),
				cases: captured,
			},
			null,
			2,
		)}\n`,
	);
} finally {
	await browser.close();
}
