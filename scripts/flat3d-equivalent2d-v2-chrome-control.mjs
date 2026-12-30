import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";
const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out || !process.env.PLAYWRIGHT_CORE)
	throw Error("Pass --chrome, --out and PLAYWRIGHT_CORE");
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const inputBytes = readFileSync(
	new URL(
		"../crates/turbo-dom-layout/tests/fixtures/flat3d-origin-chrome158-r3.json",
		import.meta.url,
	),
);
if (
	sha(inputBytes) !==
	"43c0b7128d6dc05c851a03c56589380542abc49a98c60c57178a210a1629fe0e"
)
	throw Error("Unexpected source control bytes");
const source = JSON.parse(inputBytes);
const { chromium } = createRequire(import.meta.url)(
	process.env.PLAYWRIGHT_CORE,
);
const launchArgs = ["--use-mock-keychain", "--password-store=basic"];
const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args: launchArgs,
});
try {
	const page = await browser.newPage({
		viewport: { width: 320, height: 240 },
		deviceScaleFactor: 1,
	});
	const cases = [];
	for (const [index, input] of source.cases.entries()) {
		if (input.preserve) continue;
		await page.setContent(input.html);
		const originalPng = await page.screenshot();
		const originalRects = await page.evaluate(() =>
			["owner", "target"].map((id) => {
				const r = document.getElementById(id).getBoundingClientRect();
				return [r.x, r.y, r.width, r.height];
			}),
		);
		const projected = await page.evaluate(() => {
			const descriptions = ["owner", "target"].map((id) => {
				const element = document.getElementById(id);
				const computed = getComputedStyle(element);
				const origin = computed.transformOrigin
					.split(" ")
					.map(Number.parseFloat);
				if (typeof element.computedStyleMap !== "function")
					throw Error("CSS Typed OM unavailable");
				const typed = element.computedStyleMap().get("transform");
				let base;
				if (typed instanceof CSSKeywordValue && typed.value === "none") {
					base = new DOMMatrix();
				} else {
					if (typeof typed?.toMatrix !== "function")
						throw Error("Full-precision transform matrix unavailable");
					base = typed.toMatrix();
				}
				const fullMatrix = [...base.toFloat64Array()];
				if (!fullMatrix.every(Number.isFinite))
					throw Error("Nonfinite source matrix");
				const matrix = new DOMMatrix()
					.translate(origin[0], origin[1], origin[2] || 0)
					.multiply(base)
					.translate(-origin[0], -origin[1], -(origin[2] || 0));
				if (
					matrix.m14 !== 0 ||
					matrix.m24 !== 0 ||
					matrix.m34 !== 0 ||
					!(matrix.m44 > 0)
				)
					throw Error("Not homogeneous affine");
				const flat = [
					matrix.m11,
					matrix.m12,
					matrix.m21,
					matrix.m22,
					matrix.m41,
					matrix.m42,
				].map((n) => n / matrix.m44);
				if (!flat.every(Number.isFinite)) throw Error("Nonfinite projection");
				return {
					id,
					transform: computed.transform,
					projectedStyleChanged: computed.transform !== "none",
					origin: computed.transformOrigin,
					fullMatrix,
					originConjugatedMatrix: [...matrix.toFloat64Array()],
					flat,
				};
			});
			// All matrices are read before any style change.
			for (const { id, transform, flat } of descriptions) {
				if (transform === "none") continue;
				const element = document.getElementById(id);
				element.style.transform = `matrix(${flat.join(",")})`;
				element.style.transformOrigin = "0px 0px";
			}
			return descriptions;
		});
		const projectedRects = await page.evaluate(() =>
			["owner", "target"].map((id) => {
				const r = document.getElementById(id).getBoundingClientRect();
				return [r.x, r.y, r.width, r.height];
			}),
		);
		const projectedHtml = await page.content();
		const projectedPng = await page.screenshot();
		cases.push({
			sourceScene: index,
			originalHtml: input.html,
			originalRects,
			projected,
			projectedHtml,
			projectedRects,
			originalPngSha256: sha(originalPng),
			projectedPngSha256: sha(projectedPng),
			originalPng: [...originalPng],
			projectedPng: [...projectedPng],
		});
	}
	if (cases.length !== 70) throw Error("Incomplete pair inventory");
	writeFileSync(
		values.out,
		`${JSON.stringify({ browser: await browser.version(), chromeExecutableSha256: sha(readFileSync(values.chrome)), collectorSha256: sha(readFileSync(new URL(import.meta.url))), sourceSha256: sha(inputBytes), viewport: [320, 240], deviceScaleFactor: 1, launchArgs, cases }, null, 2)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
