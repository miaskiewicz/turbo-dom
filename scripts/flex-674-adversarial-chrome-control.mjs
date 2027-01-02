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
const launchArgs = ["--use-mock-keychain", "--password-store=basic"];

const definitions = {
	"flex-grow": {
		prior: "3",
		unit: "1px",
		negative: "-1",
		calc: "calc(1 + 1)",
		negativeCalc: "calc(-1)",
		dimensionCalc: "calc(1px + 1)",
		validVar: "2",
	},
	"flex-shrink": {
		prior: "2",
		unit: "1px",
		negative: "-1",
		calc: "calc(1 + 2)",
		negativeCalc: "calc(-1)",
		dimensionCalc: "calc(1px + 1)",
		validVar: "3",
	},
	"flex-basis": {
		prior: "40px",
		unit: "1banana",
		negative: "-10px",
		calc: "calc(20px + 25%)",
		negativeCalc: "calc(-10px)",
		dimensionCalc: "calc(1px + 1)",
		validVar: "30px",
	},
	flex: {
		prior: "3 2 40px",
		unit: "1px 2 30px",
		negative: "1 -2 30px",
		calc: "calc(1 + 1) 2 30px",
		negativeCalc: "calc(-1) 2 30px",
		dimensionCalc: "calc(1px + 1) 2 30px",
		validVar: "2 3 30px",
	},
};

function flexCases() {
	const cases = [];
	for (const [property, definition] of Object.entries(definitions)) {
		const variants = [
			["invalid-unit-literal", definition.unit],
			["negative-literal", definition.negative],
			["trailing-junk-literal", `${definition.prior} garbage`],
			["valid-calc", definition.calc],
			["negative-calc", definition.negativeCalc],
			["dimension-mismatch-calc", definition.dimensionCalc],
			["malformed-calc", "calc(foo)"],
			["invalid-defined-var", "var(--candidate)", "garbage"],
			["negative-defined-var", "var(--candidate)", definition.negative],
			["valid-defined-var", "var(--candidate)", definition.validVar],
			["missing-var", "var(--missing)"],
			["valid-var-fallback", `var(--missing, ${definition.validVar})`],
			[
				"empty-defined-var-with-fallback",
				`var(--candidate, ${definition.validVar})`,
				"",
			],
			["invalid-important-literal", definition.unit, undefined, " !important"],
			["invalid-important-var", "var(--candidate)", "garbage", " !important"],
		];
		for (const [label, value, custom, priority = ""] of variants) {
			for (const placement of label === "invalid-unit-literal" ||
			label === "invalid-defined-var"
				? ["same-rule", "later-rule"]
				: ["same-rule"]) {
				const width =
					property === "flex-grow"
						? 200
						: property === "flex-shrink"
							? 120
							: 200;
				const ownWidth = property === "flex-grow" ? 40 : 100;
				const peerWidth = property === "flex-shrink" ? 100 : 40;
				const prior = `${property}:${definition.prior};`;
				const following = `${property}:${value}${priority};`;
				const customDeclaration =
					custom === undefined ? "" : `--candidate:${custom};`;
				const rules =
					placement === "same-rule"
						? `#target{${customDeclaration}${prior}${following}}`
						: `#target{${customDeclaration}${prior}}#target{${following}}`;
				const html = `<!doctype html><style>body{margin:0}#container{display:flex;width:${width}px;height:40px;align-items:flex-start;flex-grow:7;flex-shrink:4;flex-basis:80px}#target{width:${ownWidth}px;height:20px;min-width:0;flex:0 1 auto}#peer{width:${peerWidth}px;height:20px;min-width:0;flex:${property === "flex-grow" ? 1 : 0} 1 auto}${rules}</style><div id=container><div id=target></div><div id=peer></div></div>`;
				cases.push({
					id: `${property}-${label}-${placement}`,
					property,
					prior: definition.prior,
					value,
					custom: custom ?? null,
					priority,
					placement,
					html,
				});
			}
		}
	}
	return cases;
}

function iframeCases() {
	const cases = [];
	for (const maximum of ["50%", "100%", "calc(100% - 5px)", "calc(50% + 5px)"])
		for (const sizing of ["content-box", "border-box"])
			for (const minimum of ["auto", "0px"])
				for (const frame of [false, true]) {
					const html = `<!doctype html><body style="margin:0"><div id=container style="display:flex;width:60px;height:40px;align-items:flex-start"><iframe id=target srcdoc="" style="width:100px;height:20px;max-width:${maximum};min-width:${minimum};box-sizing:${sizing};padding:${frame ? 3 : 0}px;border:${frame ? 2 : 0}px solid black;flex:0 1 auto"></iframe><div id=peer style="width:100px;height:20px;flex:0 1 auto"></div></div></body>`;
					cases.push({
						id: `iframe-max-${maximum}-${sizing}-min-${minimum}-frame-${frame}`,
						maximum,
						sizing,
						minimum,
						frame,
						html,
					});
				}
	return cases;
}

function xmlCases() {
	const xhtml = "http://www.w3.org/1999/xhtml",
		svg = "http://www.w3.org/2000/svg";
	const css =
		"#target{width:19px;background:rgb(255,0,0)}#rect{fill:rgb(255,0,0)}";
	const definitions = [
		["xhtml-cdata", `<style id="sheet"><![CDATA[${css}]]></style>`, "head"],
		[
			"xhtml-prefixed-cdata",
			`<h:style xmlns:h="${xhtml}" id="sheet"><![CDATA[${css}]]></h:style>`,
			"head",
		],
		[
			"xhtml-split-text-cdata",
			'<style id="sheet">#tar<![CDATA[get{width:19px;background:rgb(255,0,0)}]]><!--ignored--></style>',
			"head",
		],
		[
			"svg-cdata",
			`<svg xmlns="${svg}" width="20" height="20"><style id="sheet"><![CDATA[${css}]]></style><rect id="rect" width="10" height="10"/></svg>`,
			"body",
		],
		[
			"svg-prefixed-cdata",
			`<s:svg xmlns:s="${svg}" width="20" height="20"><s:style id="sheet"><![CDATA[${css}]]></s:style><s:rect id="rect" width="10" height="10"/></s:svg>`,
			"body",
		],
		[
			"foreign-cdata",
			`<f:style xmlns:f="urn:review:foreign" id="sheet"><![CDATA[${css}]]></f:style>`,
			"head",
		],
		[
			"foreign-text",
			`<f:style xmlns:f="urn:review:foreign" id="sheet">${css}</f:style>`,
			"head",
		],
		[
			"no-namespace-cdata",
			`<style xmlns="" id="sheet"><![CDATA[${css}]]></style>`,
			"head",
		],
	];
	return definitions.map(([id, sheet, placement]) => {
		const source = `<?xml version="1.0"?><!DOCTYPE html PUBLIC "-//W3C//DTD XHTML 1.0 Strict//EN" "http://www.w3.org/TR/xhtml1/DTD/xhtml1-strict.dtd"><html xmlns="${xhtml}"><head><style id="base">#target{width:7px;height:5px;background:rgb(255,255,255)}#rect{fill:rgb(0,0,255)}</style>${placement === "head" ? sheet : ""}</head><body style="margin:0"><div id="target"/>${placement === "body" ? sheet : ""}</body></html>`;
		return { id, source, mime: "application/xhtml+xml" };
	});
}

async function readHtml(page, entry) {
	await page.setContent(entry.html);
	return page.evaluate(({ property, value }) => {
		const rect = (element) => {
			const r = element.getBoundingClientRect();
			return [r.x, r.y, r.width, r.height];
		};
		const target = document.getElementById("target"),
			peer = document.getElementById("peer"),
			container = document.getElementById("container");
		const properties = [
			"flex-grow",
			"flex-shrink",
			"flex-basis",
			"width",
			"height",
			"min-width",
			"max-width",
			"box-sizing",
			"aspect-ratio",
			"margin-left",
			"margin-right",
			"padding-left",
			"padding-right",
			"border-left-width",
			"border-right-width",
		];
		const computed = (element) =>
			Object.fromEntries(
				properties.map((name) => [
					name,
					getComputedStyle(element).getPropertyValue(name),
				]),
			);
		return {
			contentType: document.contentType,
			compatMode: document.compatMode,
			doctype: document.doctype?.name,
			supportsDeclaration: property ? CSS.supports(property, value) : null,
			target: {
				rect: rect(target),
				computed: computed(target),
				namespace: target.namespaceURI,
				elementName: target.localName,
			},
			peer: { rect: rect(peer), computed: computed(peer) },
			container: { rect: rect(container), computed: computed(container) },
			parsedRules: [...document.styleSheets].flatMap((sheet) =>
				[...sheet.cssRules].map((rule) => ({
					cssText: rule.cssText,
					declared: rule.style
						? Object.fromEntries(
								[
									"flex",
									"flex-grow",
									"flex-shrink",
									"flex-basis",
									"--candidate",
								].map((name) => [
									name,
									{
										value: rule.style.getPropertyValue(name),
										priority: rule.style.getPropertyPriority(name),
									},
								]),
							)
						: null,
				})),
			),
		};
	}, entry);
}

const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args: launchArgs,
});
try {
	if (browser.version() !== pin.version) throw Error("Chrome version mismatch");
	const page = await browser.newPage({
		viewport: { width: 800, height: 600 },
		deviceScaleFactor: 1,
	});
	const blockedRequests = [];
	await page.route("**/*", (route) => {
		blockedRequests.push(route.request().url());
		return route.abort();
	});
	const flex = [];
	for (const entry of flexCases())
		flex.push({
			...entry,
			sourceSha256: sha(entry.html),
			...(await readHtml(page, entry)),
		});
	const iframes = [];
	for (const entry of iframeCases())
		iframes.push({
			...entry,
			sourceSha256: sha(entry.html),
			...(await readHtml(page, entry)),
		});
	await page.close();
	const xml = [];
	for (const entry of xmlCases()) {
		const xmlPage = await browser.newPage({
			viewport: { width: 800, height: 600 },
			deviceScaleFactor: 1,
		});
		const url = `https://674-control.invalid/${entry.id}.xhtml`;
		const requests = [];
		await xmlPage.route("**/*", (route) => {
			const request = route.request();
			requests.push(request.url());
			return request.url() === url
				? route.fulfill({
						status: 200,
						contentType: entry.mime,
						body: entry.source,
					})
				: route.abort();
		});
		await xmlPage.goto(url);
		const result = await xmlPage.evaluate(() => {
			const target = document.getElementById("target"),
				sheet = document.querySelector('[id="sheet"]'),
				rect = document.getElementById("rect"),
				r = target.getBoundingClientRect();
			return {
				contentType: document.contentType,
				compatMode: document.compatMode,
				rootNamespace: document.documentElement.namespaceURI,
				doctype: {
					name: document.doctype.name,
					publicId: document.doctype.publicId,
					systemId: document.doctype.systemId,
				},
				target: {
					rect: [r.x, r.y, r.width, r.height],
					width: getComputedStyle(target).width,
					background: getComputedStyle(target).backgroundColor,
				},
				rectFill: rect ? getComputedStyle(rect).fill : null,
				sheet: {
					nodeName: sheet.nodeName,
					namespace: sheet.namespaceURI,
					prefix: sheet.prefix,
					constructor: sheet.constructor.name,
					hasSheet: Boolean(sheet.sheet),
					textContent: sheet.textContent,
					children: [...sheet.childNodes].map((node) => ({
						type: node.nodeType,
						name: node.nodeName,
						data: node.data ?? null,
					})),
				},
				activeSheets: [...document.styleSheets].map((style) => ({
					owner: style.ownerNode.id,
					namespace: style.ownerNode.namespaceURI,
					cssText: [...style.cssRules].map((rule) => rule.cssText),
				})),
			};
		});
		xml.push({
			...entry,
			sourceSha256: sha(entry.source),
			resource: { url, responseMime: entry.mime, requests },
			...result,
		});
		await xmlPage.close();
	}
	writeFileSync(
		values.out,
		`${JSON.stringify({ chromeVersion: browser.version(), chromeExecutableSha256: sha(readFileSync(values.chrome)), collectorSha256: sha(readFileSync(new URL(import.meta.url))), viewport: [800, 600], deviceScaleFactor: 1, launchArgs, blockedRequests, flex, iframes, xml }, null, 2)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
