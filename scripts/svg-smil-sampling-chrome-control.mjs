// Chrome 158 control for the static SMIL sampling slice of turbo-dom#667.
// Each case builds a single <animate>/<animateTransform>/<animateMotion>/<set>
// subtree, pauses the SVG root's timeline and seeks it with
// `svg.setCurrentTime(t)`, then reads the animated value through the
// target's `getComputedStyle()` (for presentation CSS properties: fill,
// stroke, opacity, x, y, width, height, transform). The fixture pairs each
// case with the sampled values Chrome 158 returns, so a matching
// LayoutSnapshot::svg_smil_sample(source, t) must reproduce them byte-for-byte
// for discrete strings and within 1e-6 for numeric values.
//
// Usage: CHROME_EXECUTABLE=… PLAYWRIGHT_CORE=… \
//   scripts/agent/record-chrome-control.sh svg-smil-sampling <out.json>
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";

const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out || !process.env.PLAYWRIGHT_CORE)
	throw new Error("--chrome, --out and PLAYWRIGHT_CORE are required");
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_CORE);

const CASES = [
	{
		name: "linear-fill-color-mid",
		svg: '<svg id="root" xmlns="http://www.w3.org/2000/svg" width="100" height="100"><rect id="t" width="10" height="10" fill="rgb(255,0,0)"><animate attributeName="fill" from="rgb(255,0,0)" to="rgb(0,0,255)" dur="2s"/></rect></svg>',
		targetId: "t",
		attrs: ["fill"],
		samples: [0.0, 0.5, 1.0, 1.5, 2.0],
	},
	{
		name: "linear-fill-color-freeze-past-dur",
		svg: '<svg id="root" xmlns="http://www.w3.org/2000/svg" width="100" height="100"><rect id="t" width="10" height="10" fill="rgb(255,0,0)"><animate attributeName="fill" from="rgb(255,0,0)" to="rgb(0,0,255)" dur="1s" fill="freeze"/></rect></svg>',
		targetId: "t",
		attrs: ["fill"],
		samples: [0.5, 1.5, 2.5],
	},
	{
		name: "linear-fill-color-remove-past-dur",
		svg: '<svg id="root" xmlns="http://www.w3.org/2000/svg" width="100" height="100"><rect id="t" width="10" height="10" fill="rgb(0,128,0)"><animate attributeName="fill" from="rgb(255,0,0)" to="rgb(0,0,255)" dur="1s"/></rect></svg>',
		targetId: "t",
		attrs: ["fill"],
		samples: [2.5],
	},
	{
		name: "discrete-stroke-steps",
		svg: '<svg id="root" xmlns="http://www.w3.org/2000/svg" width="100" height="100"><rect id="t" width="10" height="10" stroke="rgb(0,0,0)"><animate attributeName="stroke" calcMode="discrete" values="rgb(0,0,0);rgb(0,255,0);rgb(255,0,0)" keyTimes="0;0.5;1" dur="4s" fill="freeze"/></rect></svg>',
		targetId: "t",
		attrs: ["stroke"],
		samples: [0.0, 1.5, 2.5, 3.5, 4.5],
	},
	{
		name: "linear-x-number",
		svg: '<svg id="root" xmlns="http://www.w3.org/2000/svg" width="200" height="100"><rect id="t" x="10" y="0" width="10" height="10"><animate attributeName="x" from="10" to="100" dur="2s" fill="freeze"/></rect></svg>',
		targetId: "t",
		attrs: ["x"],
		samples: [0.0, 0.5, 1.0, 1.5, 2.0, 3.0],
	},
	{
		name: "multi-values-linear-x",
		svg: '<svg id="root" xmlns="http://www.w3.org/2000/svg" width="200" height="100"><rect id="t" x="0" y="0" width="10" height="10"><animate attributeName="x" values="0;100;50" keyTimes="0;0.5;1" dur="2s" fill="freeze"/></rect></svg>',
		targetId: "t",
		attrs: ["x"],
		samples: [0.0, 0.5, 1.0, 1.5, 2.0],
	},
	{
		name: "spline-opacity-ease-in-out",
		svg: '<svg id="root" xmlns="http://www.w3.org/2000/svg" width="100" height="100"><rect id="t" width="10" height="10" opacity="0"><animate attributeName="opacity" calcMode="spline" values="0;1" keyTimes="0;1" keySplines="0.42 0 0.58 1" dur="1s" fill="freeze"/></rect></svg>',
		targetId: "t",
		attrs: ["opacity"],
		samples: [0.0, 0.25, 0.5, 0.75, 1.0],
	},
	{
		name: "spline-opacity-ease-in",
		svg: '<svg id="root" xmlns="http://www.w3.org/2000/svg" width="100" height="100"><rect id="t" width="10" height="10" opacity="0"><animate attributeName="opacity" calcMode="spline" values="0;1" keyTimes="0;1" keySplines="0.42 0 1 1" dur="1s" fill="freeze"/></rect></svg>',
		targetId: "t",
		attrs: ["opacity"],
		samples: [0.25, 0.5, 0.75],
	},
	{
		name: "repeat-indefinite-x",
		svg: '<svg id="root" xmlns="http://www.w3.org/2000/svg" width="200" height="100"><rect id="t" x="0" y="0" width="10" height="10"><animate attributeName="x" from="0" to="100" dur="1s" repeatCount="indefinite"/></rect></svg>',
		targetId: "t",
		attrs: ["x"],
		samples: [0.25, 1.25, 2.5, 5.75],
	},
	{
		name: "repeat-count-two-x",
		svg: '<svg id="root" xmlns="http://www.w3.org/2000/svg" width="200" height="100"><rect id="t" x="0" y="0" width="10" height="10"><animate attributeName="x" from="0" to="100" dur="1s" repeatCount="2" fill="freeze"/></rect></svg>',
		targetId: "t",
		attrs: ["x"],
		samples: [0.5, 1.5, 2.5],
	},
	{
		name: "by-animation-x",
		svg: '<svg id="root" xmlns="http://www.w3.org/2000/svg" width="200" height="100"><rect id="t" x="5" y="0" width="10" height="10"><animate attributeName="x" from="10" by="90" dur="1s" fill="freeze"/></rect></svg>',
		targetId: "t",
		attrs: ["x"],
		samples: [0.0, 0.5, 1.0, 1.5],
	},
	{
		name: "set-element-begin-delay",
		svg: '<svg id="root" xmlns="http://www.w3.org/2000/svg" width="100" height="100"><rect id="t" width="10" height="10" fill="rgb(255,0,0)"><set attributeName="fill" to="rgb(0,128,0)" begin="1s" dur="0.5s" fill="freeze"/></rect></svg>',
		targetId: "t",
		attrs: ["fill"],
		samples: [0.5, 1.0, 1.2, 1.6, 3.0],
	},
	{
		name: "transform-rotate-linear",
		svg: '<svg id="root" xmlns="http://www.w3.org/2000/svg" width="200" height="200"><rect id="t" x="0" y="0" width="10" height="10"><animateTransform attributeName="transform" type="rotate" from="0" to="90" dur="1s" fill="freeze"/></rect></svg>',
		targetId: "t",
		attrs: ["transform"],
		samples: [0.0, 0.5, 1.0],
	},
	{
		name: "transform-translate-linear",
		svg: '<svg id="root" xmlns="http://www.w3.org/2000/svg" width="200" height="200"><rect id="t" x="0" y="0" width="10" height="10"><animateTransform attributeName="transform" type="translate" from="0 0" to="100 50" dur="2s" fill="freeze"/></rect></svg>',
		targetId: "t",
		attrs: ["transform"],
		samples: [0.0, 1.0, 2.0],
	},
	{
		name: "transform-scale-linear",
		svg: '<svg id="root" xmlns="http://www.w3.org/2000/svg" width="200" height="200"><rect id="t" x="0" y="0" width="10" height="10"><animateTransform attributeName="transform" type="scale" from="1" to="3" dur="2s" fill="freeze"/></rect></svg>',
		targetId: "t",
		attrs: ["transform"],
		samples: [0.0, 1.0, 2.0],
	},
	{
		name: "additive-sum-x",
		svg: '<svg id="root" xmlns="http://www.w3.org/2000/svg" width="200" height="100"><rect id="t" x="10" y="0" width="10" height="10"><animate attributeName="x" from="0" to="20" dur="1s" additive="sum" fill="freeze"/></rect></svg>',
		targetId: "t",
		attrs: ["x"],
		samples: [0.0, 0.5, 1.0],
	},
	{
		name: "keytimes-plateau-x",
		svg: '<svg id="root" xmlns="http://www.w3.org/2000/svg" width="200" height="100"><rect id="t" x="0" y="0" width="10" height="10"><animate attributeName="x" values="0;50;50;100" keyTimes="0;0.25;0.75;1" dur="4s" fill="freeze"/></rect></svg>',
		targetId: "t",
		attrs: ["x"],
		samples: [0.0, 1.0, 2.0, 3.0, 4.0],
	},
];

const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args: ["--use-mock-keychain", "--password-store=basic"],
});
try {
	const page = await browser.newPage();
	const cases = [];
	for (const def of CASES) {
		await page.setContent(
			`<!doctype html><html><body>${def.svg}</body></html>`,
			{ waitUntil: "load" },
		);
		const captured = await page.evaluate(
			(spec) => {
				const svg = document.getElementById("root");
				svg.pauseAnimations();
				const target = document.getElementById(spec.targetId);
				const out = [];
				for (const t of spec.samples) {
					svg.setCurrentTime(t);
					const cs = getComputedStyle(target);
					const picked = {};
					for (const name of spec.attrs) {
						picked[name] = cs.getPropertyValue(name).trim();
					}
					out.push({ t, values: picked });
				}
				return out;
			},
			{ targetId: def.targetId, attrs: def.attrs, samples: def.samples },
		);
		cases.push({
			name: def.name,
			svg: def.svg,
			targetId: def.targetId,
			attrs: def.attrs,
			samples: captured,
		});
	}
	const executableSha256 = createHash("sha256")
		.update(readFileSync(values.chrome))
		.digest("hex");
	writeFileSync(
		values.out,
		`${JSON.stringify(
			{
				browser: `Chrome/${browser.version()}`,
				executableSha256,
				capturedAt: new Date().toISOString().slice(0, 10),
				cases,
			},
			null,
			2,
		)}\n`,
	);
} finally {
	await browser.close();
}
