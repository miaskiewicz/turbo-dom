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
		"../crates/turbo-dom-raster/tests/fixtures/flat3d-equivalent2d-chrome158-r2.json",
		import.meta.url,
	),
);
if (
	sha(inputBytes) !==
	"31edb07f081597c976e692b674076251671668c6636c885d7f1da0da85642f69"
)
	throw Error("Unexpected V2 control bytes");
const source = JSON.parse(inputBytes);
if (source.cases.length !== 70) throw Error("Incomplete V2 inventory");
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
	for (const input of source.cases) {
		// These are the exact saved bytes a native renderer will receive.
		await page.setContent(input.projectedHtml);
		const styles = await page.evaluate(() =>
			["owner", "target"].map((id) => {
				const element = document.getElementById(id);
				if (typeof element.computedStyleMap !== "function")
					throw Error("CSS Typed OM unavailable");
				const typed = element.computedStyleMap().get("transform");
				let matrix;
				if (typed instanceof CSSKeywordValue && typed.value === "none")
					matrix = new DOMMatrix();
				else {
					if (typeof typed?.toMatrix !== "function")
						throw Error("Full-precision matrix unavailable");
					matrix = typed.toMatrix();
				}
				const rect = element.getBoundingClientRect();
				const computed = getComputedStyle(element);
				return {
					id,
					transform: computed.transform,
					origin: computed.transformOrigin,
					fullMatrix: [...matrix.toFloat64Array()],
					rect: [rect.x, rect.y, rect.width, rect.height],
				};
			}),
		);
		const png = await page.screenshot();
		cases.push({
			sourceScene: input.sourceScene,
			html: input.projectedHtml,
			htmlSha256: sha(Buffer.from(input.projectedHtml)),
			styles,
			pngSha256: sha(png),
			png: [...png],
		});
	}
	writeFileSync(
		values.out,
		`${JSON.stringify({ browser: await browser.version(), chromeExecutableSha256: sha(readFileSync(values.chrome)), collectorSha256: sha(readFileSync(new URL(import.meta.url))), sourceSha256: sha(inputBytes), viewport: [320, 240], deviceScaleFactor: 1, launchArgs, cases }, null, 2)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
