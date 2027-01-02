import { readFileSync, writeFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { createRequire } from "node:module";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const here = dirname(fileURLToPath(import.meta.url));
const repo = resolve(here, "..");
const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome)
	throw new Error("Pass --chrome with the independent oracle executable");
const require = createRequire(import.meta.url);
const { chromium } = require(
	process.env.PLAYWRIGHT_CORE ||
		resolve(repo, "../turbo-surf/node_modules/playwright-core"),
);
const casesPath = resolve(
	repo,
	"crates/turbo-dom-layout/tests/fixtures/svg_gradient_stops_cases.json",
);
const cases = JSON.parse(readFileSync(casesPath, "utf8"));
const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args: ["--use-mock-keychain", "--password-store=basic"],
});
try {
	const page = await browser.newPage({ viewport: { width: 200, height: 200 } });
	for (const entry of cases) {
		entry.observed = await page.evaluate(
			async ({ svg, target }) => {
				document.body.innerHTML = svg;
				const node = document.getElementById(target);
				if (!node) throw new Error(`no element #${target}`);
				const SVG_NS = "http://www.w3.org/2000/svg";
				const kind = node.localName;
				const cs = window.getComputedStyle(node);
				const read = (name) => {
					const attr = node.getAttributeNS(null, name);
					return attr === null ? null : attr;
				};
				const stops = [];
				for (const child of node.children) {
					if (
						child.namespaceURI === SVG_NS &&
						child.localName === "stop"
					) {
						const stopCs = window.getComputedStyle(child);
						stops.push({
							offsetAttr: child.getAttributeNS(null, "offset"),
							offset: child.offset?.baseVal,
							stopColor: stopCs.stopColor,
							stopOpacity: stopCs.stopOpacity,
						});
					}
				}
				const matrix = (() => {
					const list = node.gradientTransform?.baseVal;
					if (!list || list.numberOfItems === 0) return null;
					const consolidated = list.consolidate();
					if (!consolidated) return null;
					const m = consolidated.matrix;
					return [m.a, m.b, m.c, m.d, m.e, m.f];
				})();
				const base = {
					kind,
					gradientUnits: read("gradientUnits"),
					gradientUnitsEnum: node.gradientUnits?.baseVal ?? null,
					spreadMethod: read("spreadMethod"),
					spreadMethodEnum: node.spreadMethod?.baseVal ?? null,
					gradientTransformAttr: read("gradientTransform"),
					gradientTransformMatrix: matrix,
					stops,
				};
				if (kind === "linearGradient") {
					base.endpoints = {
						x1Attr: read("x1"),
						y1Attr: read("y1"),
						x2Attr: read("x2"),
						y2Attr: read("y2"),
						x1: node.x1?.baseVal?.valueInSpecifiedUnits ?? null,
						y1: node.y1?.baseVal?.valueInSpecifiedUnits ?? null,
						x2: node.x2?.baseVal?.valueInSpecifiedUnits ?? null,
						y2: node.y2?.baseVal?.valueInSpecifiedUnits ?? null,
						x1Unit: node.x1?.baseVal?.unitType ?? null,
						y1Unit: node.y1?.baseVal?.unitType ?? null,
						x2Unit: node.x2?.baseVal?.unitType ?? null,
						y2Unit: node.y2?.baseVal?.unitType ?? null,
					};
				} else {
					base.endpoints = {
						cxAttr: read("cx"),
						cyAttr: read("cy"),
						rAttr: read("r"),
						fxAttr: read("fx"),
						fyAttr: read("fy"),
						frAttr: read("fr"),
						cx: node.cx?.baseVal?.valueInSpecifiedUnits ?? null,
						cy: node.cy?.baseVal?.valueInSpecifiedUnits ?? null,
						r: node.r?.baseVal?.valueInSpecifiedUnits ?? null,
						fx: node.fx?.baseVal?.valueInSpecifiedUnits ?? null,
						fy: node.fy?.baseVal?.valueInSpecifiedUnits ?? null,
						fr: node.fr?.baseVal?.valueInSpecifiedUnits ?? null,
						cxUnit: node.cx?.baseVal?.unitType ?? null,
						cyUnit: node.cy?.baseVal?.unitType ?? null,
						rUnit: node.r?.baseVal?.unitType ?? null,
						fxUnit: node.fx?.baseVal?.unitType ?? null,
						fyUnit: node.fy?.baseVal?.unitType ?? null,
						frUnit: node.fr?.baseVal?.unitType ?? null,
					};
				}
				return base;
			},
			{ svg: entry.svg, target: entry.target },
		);
	}
	const sha = (path) =>
		createHash("sha256").update(readFileSync(path)).digest("hex");
	writeFileSync(
		values.out ||
			resolve(
				repo,
				"crates/turbo-dom-layout/tests/fixtures/svg_gradient_stops_chrome158.json",
			),
		`${JSON.stringify(
			{
				version: browser.version(),
				probeSHA256: sha(fileURLToPath(import.meta.url)),
				casesSHA256: sha(casesPath),
				cases,
			},
			null,
			2,
		)}\n`,
	);
} finally {
	await browser.close();
}
