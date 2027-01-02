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
	for (const ownerTransform of [
		"none",
		"rotate(30deg)",
		"skewX(20deg)",
		"scale(-1,1)",
		"scale(2,.5)",
	]) {
		for (const targetTransform of [
			"none",
			"rotate(30deg)",
			"rotate(90deg)",
			"skewX(20deg)",
		]) {
			result.push({
				name: `clip-${ownerTransform}-${targetTransform}`,
				html: `<!doctype html><style>body{margin:0}#owner{position:absolute;left:150px;top:100px;width:20px;height:20px;overflow:hidden;transform:${ownerTransform};transform-origin:0 0}#target{position:absolute;left:-10px;top:-5px;width:40px;height:30px;transform:${targetTransform};transform-origin:0 0;background:red}</style><div id=owner><div id=target></div></div>`,
				local: true,
				ownerSamples: true,
			});
		}
	}
	for (const width of [0.01, 1 / 64, 0.25, 1]) {
		for (const transform of [
			"none",
			"rotate(30deg)",
			"scale(.0001,1)",
			"matrix(1,1,1,1.000001,0,0)",
			"matrix(1,1,1,1.000000000001,0,0)",
			"scale(0)",
		]) {
			result.push({
				name: `thin-${width}-${transform}`,
				html: `<!doctype html><style>body{margin:0}#target{position:absolute;left:150px;top:100px;width:${width}px;height:30px;transform:${transform};transform-origin:0 0;background:red}</style><div id=target></div>`,
				local: true,
			});
		}
	}
	result.push({
		name: "viewport-hidden",
		html: "<!doctype html><style>html{overflow:hidden}body{margin:0}#target{position:absolute;left:-10px;top:-10px;width:420px;height:320px;background:red}</style><div id=target></div>",
		points: [
			-1.01,
			-1,
			-0.51,
			-0.5,
			-0.49,
			-1 / 64,
			-0.01,
			0,
			0.01,
			399,
			399.49,
			399.5,
			399.51,
			399.99,
			400,
		]
			.map((x) => [x, 5])
			.concat(
				[
					-1.01,
					-1,
					-0.51,
					-0.5,
					-0.49,
					-1 / 64,
					-0.01,
					0,
					0.01,
					299,
					299.49,
					299.5,
					299.51,
					299.99,
					300,
				].map((y) => [5, y]),
			),
	});
	return result;
}

async function measure(page, specimen) {
	await page.setContent(specimen.html);
	return page.evaluate(({ local, points, ownerSamples }) => {
		const target = document.getElementById("target");
		const rect = target.getBoundingClientRect();
		const resolved = getComputedStyle(target);
		const localSize = [
			Number.parseFloat(resolved.width),
			Number.parseFloat(resolved.height),
		];
		function nodeSize(node) {
			return node.id
				? [
						Number.parseFloat(getComputedStyle(node).width),
						Number.parseFloat(getComputedStyle(node).height),
					]
				: null;
		}
		function ownerGrid(world) {
			const result = [];
			for (const x of [-1, -0.75, -0.5, 0, 0.5, 10, 19.5, 20, 20.5]) {
				for (const y of [-1, -0.75, -0.5, 0, 0.5, 10, 19.5, 20, 20.5]) {
					const p = world.transformPoint({ x, y });
					result.push([p.x, p.y]);
				}
			}
			return result;
		}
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
				worldMatrix: [
					matrix.a,
					matrix.b,
					matrix.c,
					matrix.d,
					matrix.e,
					matrix.f,
				],
				resolvedSize: nodeSize(node),
			});
		}
		const samples = points ? [...points] : [];
		if (local) {
			for (const [x, y] of [
				[0, localSize[1] / 2],
				[localSize[0], localSize[1] / 2],
				[localSize[0] / 2, 0],
				[localSize[0] / 2, localSize[1]],
				[0, 0],
				localSize,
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
		if (ownerSamples) {
			const owner = usedMatrices.find((node) => node.id === "owner");
			const world = new DOMMatrix(owner.worldMatrix);
			samples.push(...ownerGrid(world));
		}
		return {
			rect: [rect.x, rect.y, rect.width, rect.height],
			usedMatrices,
			localSize,
			viewport: {
				inner: [innerWidth, innerHeight],
				client: [
					document.documentElement.clientWidth,
					document.documentElement.clientHeight,
				],
				scroll: [scrollX, scrollY],
				documentScroll: [
					document.documentElement.scrollWidth,
					document.documentElement.scrollHeight,
				],
			},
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
