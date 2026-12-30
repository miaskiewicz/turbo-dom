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
function add(
	id,
	category,
	extra = "",
	childExtra = "",
	body = '<div id="inner0"></div><div id="inner1"></div>',
) {
	const css = `html,body{margin:0;padding:0}#container{display:flex;align-items:flex-start;width:50px;height:80px}#target{display:flex;flex-direction:row;flex-wrap:nowrap;width:200px;min-width:auto;flex:0 1 auto}#target>div{width:50px;min-width:50px;height:10px;flex:none}${extra}${childExtra}`;
	cases.push({
		id,
		category,
		css,
		body,
		html: `<!doctype html><meta charset="utf-8"><style>${css}</style><div id="container"><div id="target">${body}</div></div>`,
	});
}
add("forced-row", "forced-floor");
add(
	"forced-row-reverse",
	"forced-floor",
	"#target{flex-direction:row-reverse}",
);
add(
	"forced-three",
	"forced-floor",
	"",
	"#target>#inner0{width:30px;min-width:30px}#target>#inner1{width:40px;min-width:40px}#target>#inner2{width:50px;min-width:50px}",
	'<div id="inner0"></div><div id="inner1"></div><div id="inner2"></div>',
);
add("forced-fixed-gap", "forced-floor", "#target{gap:5px}");
add("forced-gap-pair", "forced-floor", "#target{gap:9px 3px}");
add(
	"forced-signed-margins",
	"forced-floor",
	"",
	"#inner0{margin-left:-5px;margin-right:2px}#inner1{margin-left:3px;margin-right:-4px}",
);
add(
	"forced-content-box-frame",
	"forced-floor",
	"",
	"#target>div{padding:3px;border:2px solid black;box-sizing:content-box}",
);
add(
	"forced-border-box-frame",
	"forced-floor",
	"",
	"#target>div{padding:3px;border:2px solid black;box-sizing:border-box}",
);
add(
	"forced-parent-frame",
	"forced-floor",
	"#target{padding:2px;border:3px solid black}",
);
add("forced-own-min-zero", "own-constraint", "#target{min-width:0}");
add("forced-own-max", "own-constraint", "#target{max-width:80px}");
add("forced-own-min", "own-constraint", "#target{min-width:120px}");
add("forced-own-preferred-cap", "own-constraint", "#target{width:40px}");
add(
	"forced-absolute-excluded",
	"forced-floor",
	"#target{position:relative}",
	"#absolute{position:absolute;width:500px;min-width:500px}",
	'<div id="inner0"></div><div id="inner1"></div><div id="absolute"></div>',
);
add("forced-empty", "non-row-floor", "", "", "");
add(
	"forced-only-absolute",
	"non-row-floor",
	"#target{position:relative}",
	"#absolute{position:absolute;width:500px;min-width:500px}",
	'<div id="absolute"></div>',
);
add("forced-wrap", "non-row-floor", "#target{flex-wrap:wrap}");
add("forced-wrap-reverse", "non-row-floor", "#target{flex-wrap:wrap-reverse}");
add("forced-column", "non-row-floor", "#target{flex-direction:column}");
add("unproved-auto-margin", "unproved", "", "#inner0{margin-left:auto}");
add("unproved-percent-margin", "unproved", "", "#inner0{margin-left:10%}");
add("unproved-percent-padding", "unproved", "", "#inner0{padding-left:10%}");
add("unproved-percent-gap", "unproved", "#target{gap:10%}");
add("unproved-auto-child-min", "unproved", "", "#target>div{min-width:auto}");
add("unproved-collapse", "unproved", "", "#inner0{visibility:collapse}");
add("unproved-vertical", "unproved", "#target{writing-mode:vertical-rl}");
add("forced-size-containment", "non-row-floor", "#target{contain:size}");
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
					"visibility",
					"writing-mode",
					"contain",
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
		`${JSON.stringify({ schema: 1, purpose: "Independent raw forced-minimum lower-bound controls; unproved profiles retained; no expected synthesis or performance measurements", chrome: { version: browser.version(), executable: values.chrome, executableSha256: pin.executable_sha256, launchArgs }, collectorSha256: sha(readFileSync(import.meta.filename)), caseCount: cases.length, observationCount: observations.length, observations }, null, 2)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
