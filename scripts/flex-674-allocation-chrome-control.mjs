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
const pin = JSON.parse(
	readFileSync(new URL("agent/chrome-oracle-pin.json", import.meta.url)),
);
if (sha(readFileSync(values.chrome)) !== pin.executable_sha256)
	throw Error("Chrome executable hash mismatch");
const { chromium } = createRequire(import.meta.url)(
	process.env.PLAYWRIGHT_CORE,
);
const cases = [];
function add(id, category, css, body) {
	cases.push({
		id,
		category,
		css,
		body,
		html: `<!doctype html><meta charset="utf-8"><style>html,body{margin:0;padding:0}#container{display:flex;align-items:flex-start;height:80px}.item{height:20px;min-width:0}${css}</style>${body}`,
	});
}
const items = (n) =>
	Array.from(
		{ length: n },
		(_, i) => `<div id="item${i}" class="item"></div>`,
	).join("");
const row = (n) => `<div id="container">${items(n)}</div>`;
for (const n of [2, 3, 5]) {
	for (const width of [100, 101, 103]) {
		add(
			`equal-${n}-width-${width}`,
			"allocation",
			`#container{width:${width}px}.item{flex:1 1 0px}`,
			row(n),
		);
	}
}
for (const width of [100, 101, 103]) {
	add(
		`unequal-grow-${width}`,
		"allocation",
		`#container{width:${width}px}.item{flex:1 1 0px}#item1{flex-grow:2}#item2{flex-grow:3}`,
		row(3),
	);
	add(
		`unequal-shrink-${width}`,
		"allocation",
		`#container{width:${width}px}.item{width:80px;flex:0 1 auto}#item1{flex-shrink:2}#item2{flex-shrink:3}`,
		row(3),
	);
}
for (const direction of ["row", "row-reverse"]) {
	for (const ordered of [false, true]) {
		add(
			`direction-${direction}-order-${ordered}`,
			"allocation",
			`#container{width:101px;flex-direction:${direction}}.item{flex:1 1 0px}${ordered ? "#item0{order:2}#item1{order:-1}" : ""}`,
			row(3),
		);
	}
}
for (const wrap of ["wrap", "wrap-reverse"]) {
	for (const gap of ["0px", "0.5px"]) {
		add(
			`wrap-${wrap}-gap-${gap}`,
			"allocation",
			`#container{width:101px;flex-wrap:${wrap};gap:${gap};align-content:flex-start}.item{flex:1 1 40px}`,
			row(5),
		);
	}
}
for (const n of [3, 5]) {
	for (const gap of ["1px", "0.25px", "0.5px", "1.333px"]) {
		add(
			`gap-${n}-${gap}`,
			"allocation",
			`#container{width:101px;gap:${gap}}.item{flex:1 1 0px}`,
			row(n),
		);
	}
}
for (const width of [100, 101, 103]) {
	add(
		`nested-allocation-${width}`,
		"allocation",
		`#container{width:${width}px}.item{flex:1 1 0px}#item0{display:flex;gap:0.5px}#inner0,#inner1,#inner2{flex:1 1 0px;min-width:0;height:10px}`,
		'<div id="container"><div id="item0" class="item"><div id="inner0"></div><div id="inner1"></div><div id="inner2"></div></div><div id="item1" class="item"></div><div id="item2" class="item"></div></div>',
	);
}
for (const tag of ["input", "textarea", "select", "button"]) {
	for (const width of ["auto", "100px"]) {
		for (const minimum of ["auto", "0px"]) {
			const control =
				tag === "input"
					? '<input id="target" type="text" value="">'
					: `<${tag} id="target"></${tag}>`;
			add(
				`form-${tag}-width-${width}-min-${minimum}`,
				"form-control",
				`#container{width:60px}#target{width:${width};min-width:${minimum};flex:0 1 auto}#peer{width:100px;min-width:0;flex:0 1 auto;height:20px}`,
				`<div id="container">${control}<div id="peer"></div></div>`,
			);
		}
	}
}
for (const display of ["flex", "block"]) {
	for (const direction of ["row", "column"]) {
		for (const minimum of ["auto", "0px"]) {
			add(
				`nested-min-${display}-${direction}-${minimum}`,
				"nested-minimum",
				`#container{width:50px}#target{display:${display};flex-direction:${direction};flex-wrap:nowrap;width:100px;min-width:${minimum};flex:0 1 auto}#target>div{width:50px;min-width:50px;height:10px;flex:none}`,
				'<div id="container"><div id="target"><div id="inner0"></div><div id="inner1"></div></div></div>',
			);
		}
	}
}
if (new Set(cases.map((entry) => entry.id)).size !== cases.length)
	throw Error("Duplicate case identity");
const launchArgs = ["--use-mock-keychain", "--password-store=basic"];
const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args: launchArgs,
});
try {
	if (browser.version() !== pin.version) throw Error("Chrome version mismatch");
	const observations = [];
	for (const dpr of [1, 2]) {
		const context = await browser.newContext({
			viewport: { width: 800, height: 600 },
			deviceScaleFactor: dpr,
		});
		const blockedRequests = [];
		await context.route("**/*", (route) => {
			blockedRequests.push(route.request().url());
			return route.abort();
		});
		const page = await context.newPage();
		for (const entry of cases) {
			await page.setContent(entry.html);
			const raw = await page.evaluate(() => {
				const properties = [
					"display",
					"width",
					"height",
					"min-width",
					"max-width",
					"flex-grow",
					"flex-shrink",
					"flex-basis",
					"flex-direction",
					"flex-wrap",
					"order",
					"gap",
					"column-gap",
					"row-gap",
					"box-sizing",
					"margin-left",
					"margin-right",
					"padding-left",
					"padding-right",
					"border-left-width",
					"border-right-width",
					"font-family",
					"font-size",
					"appearance",
				];
				return {
					devicePixelRatio,
					contentType: document.contentType,
					compatMode: document.compatMode,
					nodes: [...document.querySelectorAll("[id]")].map((element) => {
						const rect = element.getBoundingClientRect();
						const style = getComputedStyle(element);
						return {
							id: element.id,
							tag: element.localName,
							parent: element.parentElement.id || null,
							rect: {
								x: rect.x,
								y: rect.y,
								width: rect.width,
								height: rect.height,
								left: rect.left,
								right: rect.right,
								top: rect.top,
								bottom: rect.bottom,
							},
							computed: Object.fromEntries(
								properties.map((name) => [name, style.getPropertyValue(name)]),
							),
						};
					}),
					parsedRules: [...document.styleSheets].flatMap((sheet) =>
						[...sheet.cssRules].map((rule) => rule.cssText),
					),
				};
			});
			observations.push({
				...entry,
				dpr,
				sourceSha256: sha(entry.html),
				blockedRequests: [...blockedRequests],
				...raw,
			});
		}
		await context.close();
	}
	writeFileSync(
		values.out,
		`${JSON.stringify({ schema: 1, purpose: "Independent raw flex allocation and minimum controls; no expected synthesis or performance measurements", chrome: { version: browser.version(), executable: values.chrome, executableSha256: pin.executable_sha256, launchArgs }, collectorSha256: sha(readFileSync(import.meta.filename)), caseCount: cases.length, observationCount: observations.length, observations }, null, 2)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
