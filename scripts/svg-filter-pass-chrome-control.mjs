// Capture Chrome 158's resolved `<filter>` element plus its primitive chain
// for turbo-dom-layout's `svg_filter_pass` accessor (turbo-dom#667). Each
// case names the admitted or rejected `<filter>` primitives; Chrome reports
// per-primitive attributes (values, inputs, results, filter region) through
// the same `SVGFE*Element` DOM surface the Rust module reads.
//
// The narrow set admitted by the module is: feGaussianBlur, feOffset,
// feColorMatrix, feComponentTransfer (feFuncR/G/B/A), feMerge (feMergeNode),
// feFlood, feComposite, feBlend, feImage. The rejected set — feConvolveMatrix,
// feDiffuseLighting, feSpecularLighting, feDisplacementMap, feMorphology,
// feTurbulence — is represented so the test can prove the module declines
// with a typed error.
//
// Usage: CHROME_EXECUTABLE=… PLAYWRIGHT_CORE=… \
//   scripts/agent/record-chrome-control.sh svg-filter-pass <out.json>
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

// Each case names its `<filter>` attributes (filterUnits, primitiveUnits,
// x, y, width, height) and the ordered list of primitive element names
// with the attributes Chrome exposes through the DOM. `admitted` is the
// module's expected verdict; `rejection` names the rejected primitive when
// the whole chain must decline.
const CASES = [
	{
		name: "gaussian-blur-single-stddev",
		filter: {
			filterUnits: "objectBoundingBox",
			primitiveUnits: "userSpaceOnUse",
			x: "-10%",
			y: "-10%",
			width: "120%",
			height: "120%",
		},
		primitives: [
			{
				tag: "feGaussianBlur",
				attrs: { stdDeviation: "3", in: "SourceGraphic", result: "blur1" },
			},
		],
		admitted: true,
	},
	{
		name: "gaussian-blur-xy-stddev",
		filter: {
			filterUnits: "userSpaceOnUse",
			primitiveUnits: "userSpaceOnUse",
			x: "0",
			y: "0",
			width: "200",
			height: "100",
		},
		primitives: [
			{
				tag: "feGaussianBlur",
				attrs: { stdDeviation: "4 2", in: "SourceAlpha" },
			},
		],
		admitted: true,
	},
	{
		name: "offset-dx-dy",
		filter: {
			filterUnits: "objectBoundingBox",
			primitiveUnits: "userSpaceOnUse",
			x: "0%",
			y: "0%",
			width: "100%",
			height: "100%",
		},
		primitives: [
			{
				tag: "feOffset",
				attrs: { in: "SourceGraphic", dx: "5", dy: "7", result: "shift" },
			},
		],
		admitted: true,
	},
	{
		name: "color-matrix-saturate",
		filter: {
			filterUnits: "objectBoundingBox",
			primitiveUnits: "userSpaceOnUse",
			x: "0%",
			y: "0%",
			width: "100%",
			height: "100%",
		},
		primitives: [
			{
				tag: "feColorMatrix",
				attrs: { in: "SourceGraphic", type: "saturate", values: "0.5" },
			},
		],
		admitted: true,
	},
	{
		name: "color-matrix-full",
		filter: {
			filterUnits: "userSpaceOnUse",
			primitiveUnits: "userSpaceOnUse",
			x: "0",
			y: "0",
			width: "100",
			height: "100",
		},
		primitives: [
			{
				tag: "feColorMatrix",
				attrs: {
					in: "SourceGraphic",
					type: "matrix",
					values: "1 0 0 0 0  0 1 0 0 0  0 0 1 0 0  0 0 0 1 0",
				},
			},
		],
		admitted: true,
	},
	{
		name: "component-transfer-table",
		filter: {
			filterUnits: "objectBoundingBox",
			primitiveUnits: "userSpaceOnUse",
			x: "0%",
			y: "0%",
			width: "100%",
			height: "100%",
		},
		primitives: [
			{
				tag: "feComponentTransfer",
				attrs: { in: "SourceGraphic", result: "ct" },
				children: [
					{ tag: "feFuncR", attrs: { type: "table", tableValues: "0 0.5 1" } },
					{ tag: "feFuncG", attrs: { type: "identity" } },
					{
						tag: "feFuncB",
						attrs: { type: "linear", slope: "0.8", intercept: "0.1" },
					},
					{
						tag: "feFuncA",
						attrs: {
							type: "gamma",
							amplitude: "1",
							exponent: "0.5",
							offset: "0",
						},
					},
				],
			},
		],
		admitted: true,
	},
	{
		name: "merge-two-nodes",
		filter: {
			filterUnits: "userSpaceOnUse",
			primitiveUnits: "userSpaceOnUse",
			x: "0",
			y: "0",
			width: "200",
			height: "100",
		},
		primitives: [
			{
				tag: "feOffset",
				attrs: { in: "SourceGraphic", dx: "2", dy: "2", result: "a" },
			},
			{
				tag: "feGaussianBlur",
				attrs: { in: "a", stdDeviation: "1", result: "b" },
			},
			{
				tag: "feMerge",
				attrs: { result: "merged" },
				children: [
					{ tag: "feMergeNode", attrs: { in: "b" } },
					{ tag: "feMergeNode", attrs: { in: "SourceGraphic" } },
				],
			},
		],
		admitted: true,
	},
	{
		name: "flood-rgba",
		filter: {
			filterUnits: "userSpaceOnUse",
			primitiveUnits: "userSpaceOnUse",
			x: "0",
			y: "0",
			width: "100",
			height: "100",
		},
		primitives: [
			{
				tag: "feFlood",
				attrs: {
					"flood-color": "rgb(32, 64, 128)",
					"flood-opacity": "0.75",
					result: "fill",
				},
			},
		],
		admitted: true,
	},
	{
		name: "composite-arithmetic",
		filter: {
			filterUnits: "userSpaceOnUse",
			primitiveUnits: "userSpaceOnUse",
			x: "0",
			y: "0",
			width: "100",
			height: "100",
		},
		primitives: [
			{
				tag: "feFlood",
				attrs: { "flood-color": "#f00", "flood-opacity": "1", result: "fill" },
			},
			{
				tag: "feComposite",
				attrs: {
					in: "fill",
					in2: "SourceGraphic",
					operator: "arithmetic",
					k1: "0.5",
					k2: "0.25",
					k3: "0.1",
					k4: "0",
					result: "comp",
				},
			},
		],
		admitted: true,
	},
	{
		name: "blend-multiply",
		filter: {
			filterUnits: "userSpaceOnUse",
			primitiveUnits: "userSpaceOnUse",
			x: "0",
			y: "0",
			width: "200",
			height: "200",
		},
		primitives: [
			{ tag: "feFlood", attrs: { "flood-color": "#00f", result: "fill" } },
			{
				tag: "feBlend",
				attrs: {
					in: "fill",
					in2: "SourceGraphic",
					mode: "multiply",
					result: "blended",
				},
			},
		],
		admitted: true,
	},
	{
		name: "image-href",
		filter: {
			filterUnits: "userSpaceOnUse",
			primitiveUnits: "userSpaceOnUse",
			x: "0",
			y: "0",
			width: "128",
			height: "128",
		},
		primitives: [
			{
				tag: "feImage",
				attrs: {
					href: "https://example.invalid/mask.png",
					preserveAspectRatio: "xMidYMid meet",
					result: "img",
				},
			},
		],
		admitted: true,
	},
	{
		name: "reject-feConvolveMatrix",
		filter: {
			filterUnits: "objectBoundingBox",
			primitiveUnits: "userSpaceOnUse",
			x: "0%",
			y: "0%",
			width: "100%",
			height: "100%",
		},
		primitives: [
			{
				tag: "feConvolveMatrix",
				attrs: {
					in: "SourceGraphic",
					order: "3",
					kernelMatrix: "0 0 0 0 1 0 0 0 0",
				},
			},
		],
		admitted: false,
		rejection: "feConvolveMatrix",
	},
	{
		name: "reject-feDiffuseLighting",
		filter: {
			filterUnits: "objectBoundingBox",
			primitiveUnits: "userSpaceOnUse",
			x: "0%",
			y: "0%",
			width: "100%",
			height: "100%",
		},
		primitives: [
			{
				tag: "feDiffuseLighting",
				attrs: { in: "SourceGraphic", surfaceScale: "1" },
			},
		],
		admitted: false,
		rejection: "feDiffuseLighting",
	},
	{
		name: "reject-feSpecularLighting",
		filter: {
			filterUnits: "objectBoundingBox",
			primitiveUnits: "userSpaceOnUse",
			x: "0%",
			y: "0%",
			width: "100%",
			height: "100%",
		},
		primitives: [
			{
				tag: "feSpecularLighting",
				attrs: {
					in: "SourceGraphic",
					surfaceScale: "1",
					specularExponent: "20",
				},
			},
		],
		admitted: false,
		rejection: "feSpecularLighting",
	},
	{
		name: "reject-feDisplacementMap",
		filter: {
			filterUnits: "userSpaceOnUse",
			primitiveUnits: "userSpaceOnUse",
			x: "0",
			y: "0",
			width: "100",
			height: "100",
		},
		primitives: [
			{ tag: "feOffset", attrs: { in: "SourceGraphic", dx: "0", dy: "0" } },
			{
				tag: "feDisplacementMap",
				attrs: { in: "SourceGraphic", in2: "SourceGraphic", scale: "8" },
			},
		],
		admitted: false,
		rejection: "feDisplacementMap",
	},
	{
		name: "reject-feMorphology-then-feTurbulence",
		filter: {
			filterUnits: "userSpaceOnUse",
			primitiveUnits: "userSpaceOnUse",
			x: "0",
			y: "0",
			width: "100",
			height: "100",
		},
		primitives: [
			{
				tag: "feMorphology",
				attrs: { in: "SourceGraphic", operator: "dilate", radius: "2" },
			},
			{ tag: "feTurbulence", attrs: { baseFrequency: "0.05" } },
		],
		admitted: false,
		rejection: "feMorphology",
	},
];

const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args: ["--use-mock-keychain", "--password-store=basic"],
});
try {
	const page = await browser.newPage();
	await page.setContent(
		'<!doctype html><svg xmlns="http://www.w3.org/2000/svg" width="500" height="500"><defs></defs></svg>',
	);
	const results = await page.evaluate((cases) => {
		const SVG_NS = "http://www.w3.org/2000/svg";
		const XLINK_NS = "http://www.w3.org/1999/xlink";
		const svg = document.querySelector("svg");
		const defs = svg.querySelector("defs");
		// The default input of the first primitive is `SourceGraphic`; later
		// primitives default to the previous one's `result` (or `SourceGraphic`
		// when none). Chrome reports the raw attribute, so the test module
		// resolves these defaults itself.
		const readAttr = (el, name) =>
			el.hasAttribute(name) ? el.getAttribute(name) : null;
		const readFilter = (f) => ({
			filterUnits: f.getAttribute("filterUnits"),
			primitiveUnits: f.getAttribute("primitiveUnits"),
			x: readAttr(f, "x"),
			y: readAttr(f, "y"),
			width: readAttr(f, "width"),
			height: readAttr(f, "height"),
			xBaseVal: f.x.baseVal.value,
			yBaseVal: f.y.baseVal.value,
			widthBaseVal: f.width.baseVal.value,
			heightBaseVal: f.height.baseVal.value,
		});
		const readPrimitive = (el) => {
			const data = { tag: el.localName, attrs: {} };
			for (const attr of el.attributes) {
				const qname = attr.prefix
					? `${attr.prefix}:${attr.localName}`
					: attr.localName;
				data.attrs[qname] = attr.value;
			}
			if (el.children.length > 0) {
				data.children = [];
				for (const child of el.children)
					data.children.push(readPrimitive(child));
			}
			return data;
		};
		const out = [];
		for (const spec of cases) {
			while (defs.firstChild) defs.removeChild(defs.firstChild);
			const filter = document.createElementNS(SVG_NS, "filter");
			filter.setAttribute("id", "f");
			for (const [k, v] of Object.entries(spec.filter))
				if (v != null) filter.setAttribute(k, v);
			defs.appendChild(filter);
			for (const p of spec.primitives) {
				const el = document.createElementNS(SVG_NS, p.tag);
				for (const [k, v] of Object.entries(p.attrs || {})) {
					if (k === "href") el.setAttributeNS(XLINK_NS, "xlink:href", v);
					else el.setAttribute(k, v);
				}
				if (p.children) {
					for (const c of p.children) {
						const ce = document.createElementNS(SVG_NS, c.tag);
						for (const [k, v] of Object.entries(c.attrs || {}))
							ce.setAttribute(k, v);
						el.appendChild(ce);
					}
				}
				filter.appendChild(el);
			}
			out.push({
				name: spec.name,
				filter: readFilter(filter),
				primitives: Array.from(filter.children).map(readPrimitive),
				admitted: spec.admitted,
				rejection: spec.rejection || null,
			});
		}
		return out;
	}, CASES);
	writeFileSync(
		values.out,
		`${JSON.stringify(
			{
				about:
					"Chrome 158 `<filter>` + primitive chain parity controls for turbo-dom#667. Each case names the admitted or rejected primitives; the Rust module must either resolve the whole chain into `SvgFilterPass` or decline (typed error) when it meets a rejected primitive.",
				browser: browser.version(),
				generatedBy: "scripts/svg-filter-pass-chrome-control.mjs",
				capturedAt: new Date().toISOString().slice(0, 10),
				cases: results,
			},
			null,
			2,
		)}\n`,
	);
} finally {
	await browser.close();
}
