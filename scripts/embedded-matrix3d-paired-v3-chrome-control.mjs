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
		"../crates/turbo-dom-layout/tests/fixtures/embedded-matrix3d-chrome158.json",
		import.meta.url,
	),
);
if (
	sha(inputBytes) !==
	"76bfb6768ec03eced0abca0b26e4c8d40ff03f128c0cc5aa38a27a14b93e377b"
)
	throw Error("Unexpected phase1 control bytes");
const source = JSON.parse(inputBytes);
if (source.cases.length !== 72) throw Error("Incomplete original inventory");
const controls = source.cases.map((input, index) => ({
	...input,
	sourceKind: "original72",
	sourceScene: index,
}));
const fractional =
	"matrix3d(0.8660254037844386,0.5,0,0,-0.5,0.8660254037844386,0,0,0,0,1,0,0.25,0.5,0,1)";
for (const transform of [
	"matrix3d(0.5,0,0,0,0,1,0,0,0,0,1,0,0.25,0.5,0,1)",
	fractional,
	"matrix3d(1,0.2,0,0,0.3,1,0,0,0,0,1,0,0.25,0.5,0,1)",
	`translate(10.25px,20.5px) ${fractional}`,
	`${fractional} translate(10.25px,20.5px)`,
	`scale(0.75,1.25) ${fractional}`,
	`${fractional} scale(0.75,1.25)`,
]) {
	for (const input of source.cases.slice(0, 8)) {
		const html = input.html.replace(
			`transform:${input.transform};`,
			`transform:${transform};`,
		);
		if (html === input.html) throw Error("No owner transform replacement");
		controls.push({
			...input,
			transform,
			html,
			sourceKind: "fractional56",
			sourceScene: controls.length,
		});
	}
}
if (controls.length !== 128) throw Error("Incomplete expanded inventory");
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
	async function frame(points) {
		const geometry = await page.evaluate((points) => {
			const rects = Object.fromEntries(
				["owner", "inner", "target", "unrelated"]
					.filter((id) => document.getElementById(id))
					.map((id) => {
						const r = document.getElementById(id).getBoundingClientRect();
						return [id, [r.x, r.y, r.width, r.height]];
					}),
			);
			const owner = document.getElementById("owner");
			if (typeof owner.computedStyleMap !== "function")
				throw Error("CSS Typed OM unavailable");
			const typed = owner.computedStyleMap().get("transform");
			if (typeof typed?.toMatrix !== "function")
				throw Error("Full matrix unavailable");
			const ownerTransform = {
				fullMatrix: [...typed.toMatrix().toFloat64Array()],
				origin: getComputedStyle(owner).transformOrigin,
				computed: getComputedStyle(owner).transform,
				specified: owner.style.transform,
			};
			return {
				ownerTransform,
				rects,
				topHits: points.map(
					([x, y]) => document.elementFromPoint(x, y)?.id || null,
				),
			};
		}, points);
		const png = await page.screenshot();
		return { ...geometry, pngSha256: sha(png), png: [...png] };
	}
	const cases = [];
	const full = process.env.TURBO_DOM_MATRIX3D_PAIR_FULL === "1";
	const selected = full ? controls : controls.slice(0, 1);
	for (const input of selected) {
		if (input.points.length !== 192) throw Error("Incomplete point inventory");
		await page.setContent(input.html);
		const original = await frame(input.points);
		const conversion = await page.evaluate((expectedTransform) => {
			const owner = document.getElementById("owner");
			if (
				typeof owner.computedStyleMap !== "function" ||
				!owner.attributeStyleMap
			)
				throw Error("CSS Typed OM unavailable");
			const rawStyle = owner.getAttribute("style");
			if (!rawStyle.includes(`transform:${expectedTransform};`))
				throw Error("Original authored transform bytes differ");
			if ([...expectedTransform.matchAll(/matrix3d\(/gi)].length !== 1)
				throw Error("Expected exactly one authored matrix3d token");
			const authored = owner.attributeStyleMap.get("transform");
			if (!(authored instanceof CSSTransformValue))
				throw Error("Authored transform list unavailable");
			const typed = owner.computedStyleMap().get("transform");
			if (!(typed instanceof CSSTransformValue))
				throw Error("Used transform list unavailable");
			const authoredComponents = [...authored].map((component) => ({
				type: component.constructor.name,
				is2D: component.is2D,
				text: component.toString(),
				matrix: [...component.toMatrix().toFloat64Array()],
			}));
			const originalOrigin = getComputedStyle(owner).transformOrigin;
			const originalMatrix = [...typed.toMatrix().toFloat64Array()];
			let changed = 0;
			const components = [...authored].map((component) => {
				if (!(component instanceof CSSMatrixComponent) || component.is2D)
					return component;
				const m = component.toMatrix();
				const depth = [
					m.m13,
					m.m14,
					m.m23,
					m.m24,
					m.m31,
					m.m32,
					m.m33,
					m.m34,
					m.m43,
					m.m44,
				];
				if (depth.some((n, i) => n !== [0, 0, 0, 0, 0, 0, 1, 0, 0, 1][i]))
					throw Error("Not a strict 2D embedding");
				changed += 1;
				return new CSSMatrixComponent(
					new DOMMatrix([m.m11, m.m12, m.m21, m.m22, m.m41, m.m42]),
				);
			});
			if (changed !== 1) throw Error("Expected exactly one embedded matrix3d");
			owner.attributeStyleMap.set(
				"transform",
				new CSSTransformValue(components),
			);
			const converted = owner.computedStyleMap().get("transform");
			return {
				rawStyle,
				expectedTransform,
				authoredComponents,
				originalOrigin,
				convertedOrigin: getComputedStyle(owner).transformOrigin,
				originalMatrix,
				convertedMatrix: [...converted.toMatrix().toFloat64Array()],
				changed,
			};
		}, input.transform);
		const convertedLive = await frame(input.points);
		const convertedHtml = await page.content();
		await page.setContent(convertedHtml);
		const convertedRoundtrip = await frame(input.points);
		cases.push({
			sourceScene: input.sourceScene,
			sourceKind: input.sourceKind,
			transform: input.transform,
			origin: input.origin,
			nested: input.nested,
			clip: input.clip,
			originalHtml: input.html,
			convertedHtml,
			originalHtmlSha256: sha(Buffer.from(input.html)),
			convertedHtmlSha256: sha(Buffer.from(convertedHtml)),
			points: input.points,
			conversion,
			original,
			convertedLive,
			convertedRoundtrip,
		});
	}
	if (cases.length !== selected.length)
		throw Error("Incomplete selected inventory");
	writeFileSync(
		values.out,
		`${JSON.stringify({ mode: full ? "full128" : "authored-preflight1", selectedCount: selected.length, browser: await browser.version(), chromeExecutableSha256: sha(readFileSync(values.chrome)), collectorSha256: sha(readFileSync(new URL(import.meta.url))), sourceSha256: sha(inputBytes), viewport: [320, 240], deviceScaleFactor: 1, launchArgs, cases }, null, 2)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
