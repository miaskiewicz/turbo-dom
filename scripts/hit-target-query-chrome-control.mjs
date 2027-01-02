import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";

const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out) throw Error("Pass --chrome and --out");
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const { chromium } = createRequire(import.meta.url)(
	process.env.PLAYWRIGHT_CORE,
);
const pin = JSON.parse(
	readFileSync(new URL("./agent/chrome-oracle-pin.json", import.meta.url)),
);
if (sha(readFileSync(values.chrome)) !== pin.executable_sha256)
	throw Error("Chrome SHA mismatch");
const args = ["--use-mock-keychain", "--password-store=basic"];
const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args,
});
if (browser.version() !== pin.version) {
	await browser.close();
	throw Error("Chrome version mismatch");
}
const viewport = { width: 400, height: 300 };

function specimens() {
	const result = [];
	for (const transform of [
		"none",
		"matrix(1,0,0,1,0,0)",
		"translate(0px,0px)",
		"scale(1)",
		"rotate(0deg)",
		"translate(.25px,.75px)",
		"scale(2,.5)",
		"scale(.5,2)",
		"rotate(30deg)",
		"rotate(90deg)",
		"skewX(20deg)",
		"scale(-1,1)",
	]) {
		result.push({
			name: transform,
			html: `<!doctype html><style>body{margin:0}#target{position:absolute;left:150px;top:120px;width:40px;height:30px;transform:${transform};transform-origin:0 0;background:red}</style><div id=target></div>`,
			local: true,
		});
	}
	for (const transform of [
		"none",
		"matrix(1,0,0,1,0,0)",
		"translate(0px,0px)",
		"scale(1)",
		"rotate(0deg)",
		"scale(2,.5)",
		"rotate(30deg)",
	]) {
		result.push({
			name: `ancestor-${transform}`,
			html: `<!doctype html><style>body{margin:0}#owner{position:absolute;left:100px;top:80px;width:100px;height:80px;transform:${transform};transform-origin:0 0}#target{position:absolute;left:20px;top:20px;width:40px;height:30px;background:red;transform-origin:0 0}</style><div id=owner><div id=target></div></div>`,
			local: true,
		});
	}
	for (const right of [9.75, 10, 10.25]) {
		result.push({
			name: `common-${right}`,
			html: `<!doctype html><style>body{margin:0}#owner{position:absolute;left:100px;top:100px;width:20px;height:30px;overflow:hidden}#target{position:absolute;left:-10px;top:0;width:${right}px;height:30px;background:red}</style><div id=owner><div id=target></div></div>`,
			points: [
				[99, 110],
				[99.25, 110],
				[99.5, 110],
				[99.75, 110],
				[100, 110],
				[100.25, 110],
			],
		});
	}
	result.push({
		name: "viewport",
		html: "<!doctype html><style>body{margin:0}#target{position:absolute;left:-10px;top:-10px;width:420px;height:320px;background:red}</style><div id=target></div>",
		points: [
			[-0.01, 5],
			[0, 5],
			[399.99, 5],
			[400, 5],
			[5, -0.01],
			[5, 0],
			[5, 299.99],
			[5, 300],
		],
	});
	result.push({
		name: "nested-case26-2d",
		html: '<!doctype html><html><head><style>body{margin:0;background:white}</style></head><body><div id=unrelated style="position:absolute;left:10px;top:10px;width:12px;height:12px;background:#00ff00"></div><div id=owner style="position:absolute;left:100px;top:60px;width:90px;height:70px;background:#99bbdd;transform:matrix(2,0,0,1,3,5);transform-origin:0 0;"><div id=inner style="position:absolute;left:10px;top:8px;width:60px;height:40px;transform:translate(7px,5px) rotateZ(90deg);transform-origin:0 0"><div id=target style="position:fixed;left:12px;top:9px;width:92px;height:24px;background:#ff0000"></div></div></div></body></html>',
		points: [
			[70, 90.5],
			[70.5, 90.5],
			[71, 90.5],
			[118.5, 90.5],
			[119, 90.5],
			[70.5, 89.5],
			[70.5, 181.5],
			[70.5, 182],
		],
	});
	return result;
}

async function measure(page, specimen) {
	await page.setContent(specimen.html);
	return page.evaluate(({ local, points }) => {
		const target = document.getElementById("target");
		const rect = target.getBoundingClientRect();
		const chain = [];
		for (
			let node = target;
			node instanceof HTMLElement;
			node = node.parentElement
		)
			chain.unshift(node);
		let matrix = new DOMMatrix();
		const usedMatrices = [];
		for (const node of chain) {
			const transform = node.computedStyleMap().get("transform");
			const used =
				typeof transform.toMatrix === "function"
					? transform.toMatrix()
					: new DOMMatrix();
			matrix = matrix.translate(node.offsetLeft, node.offsetTop).multiply(used);
			usedMatrices.push({
				id: node.id,
				tag: node.tagName,
				offset: [node.offsetLeft, node.offsetTop],
				matrix: [used.a, used.b, used.c, used.d, used.e, used.f],
			});
		}
		const samples = points ? [...points] : [];
		if (local) {
			for (const [x, y] of [
				[0, 15],
				[40, 15],
				[20, 0],
				[20, 30],
				[0, 0],
				[40, 30],
			]) {
				for (const delta of [
					-1.01,
					-1,
					-0.99,
					-0.75,
					-0.5,
					-1 / 64,
					0,
					1 / 64,
					0.5,
					0.99,
					1,
				]) {
					const p = matrix.transformPoint({ x: x + delta, y: y + delta });
					samples.push([p.x, p.y]);
				}
			}
		}
		return {
			rect: [rect.x, rect.y, rect.width, rect.height],
			usedMatrices,
			localSize: [
				target.computedStyleMap().get("width").to("px").value,
				target.computedStyleMap().get("height").to("px").value,
			],
			serializedHtml: document.documentElement.outerHTML,
			points: samples.map((point) => ({
				point,
				ids: document.elementsFromPoint(...point).map((e) => e.id || e.tagName),
				top: (() => {
					const node = document.elementFromPoint(...point);
					return node ? { id: node.id, tag: node.tagName } : null;
				})(),
			})),
		};
	}, specimen);
}

try {
	const cases = [];
	const deniedRequests = [];
	for (const dpr of [1, 2]) {
		const page = await browser.newPage({ viewport, deviceScaleFactor: dpr });
		await page.route("**/*", (route) => {
			deniedRequests.push({ dpr, url: route.request().url() });
			return route.abort("blockedbyclient");
		});
		for (const specimen of specimens()) {
			const measured = await measure(page, specimen);
			cases.push({
				dpr,
				...specimen,
				htmlSha256: sha(specimen.html),
				...measured,
				serializedHtmlSha256: sha(measured.serializedHtml),
			});
		}
		await page.close();
	}
	writeFileSync(
		values.out,
		`${JSON.stringify({ browser: browser.version(), executableSha256: sha(readFileSync(values.chrome)), probeSha256: sha(readFileSync(new URL(import.meta.url))), viewport: [400, 300], args, externalNetwork: "denied", deniedRequests, cases }, null, 2)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
