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
const executableSha256 = sha(readFileSync(values.chrome));
if (executableSha256 !== pin.executable_sha256)
	throw Error("Chrome executable hash mismatch");
const fontPath = new URL(
	"../crates/turbo-dom-layout/assets/fonts/liberation-serif/LiberationSerif-Regular.ttf",
	import.meta.url,
);
const fontBytes = readFileSync(fontPath);
const fontSha256 = sha(fontBytes);
if (
	fontSha256 !==
	"9caef765d2e891c10dd73658894f01e660fe0c1c83e0bda7d6edf561d8f623d4"
)
	throw Error("Font hash mismatch");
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
	if (browser.version() !== pin.version) throw Error("Chrome version mismatch");
	const context = await browser.newContext({
		viewport: { width: 800, height: 600 },
		deviceScaleFactor: 1,
	});
	const requests = [];
	await context.route("**/*", (route) => {
		requests.push({
			url: route.request().url(),
			method: route.request().method(),
			action: "blocked",
		});
		return route.abort();
	});
	const page = await context.newPage();
	const rows = [];
	for (const size of [10, 17]) {
		for (const kind of ["float", "table", "split"]) {
			const text = kind === "split" ? "Inner <span>A</span>" : "Inner A";
			const body =
				kind === "table"
					? `<table><tr><td><table><tr><td id="text">${text}</td></tr></table></td></tr></table>`
					: `<div id="text" style="float:left">${text}</div>`;
			const html = `<!doctype html><style>@font-face{font-family:Probe;src:url(data:font/ttf;base64,${fontBytes.toString("base64")})}body{margin:0;font:${size}px/24px Probe}table{border-spacing:0}td{padding:0}</style>${body}`;
			await page.setContent(html);
			const fonts = await page.evaluate(async (fontSize) => {
				await document.fonts.load(`${fontSize}px Probe`);
				await document.fonts.ready;
				return {
					ready: document.fonts.status,
					loaded: document.fonts.check(`${fontSize}px Probe`),
					faces: Array.from(document.fonts, (face) => ({
						family: face.family,
						status: face.status,
					})),
				};
			}, size);
			if (!fonts.loaded || fonts.faces.some((face) => face.status !== "loaded"))
				throw Error("Font not loaded");
			const measure = () => {
				const element = document.querySelector("#text");
				const box = element.getBoundingClientRect();
				const range = document.createRange();
				range.selectNodeContents(element);
				const style = getComputedStyle(element);
				return {
					text: element.textContent,
					width: box.width,
					height: box.height,
					usedWidth: style.width,
					font: style.font,
					rects: Array.from(range.getClientRects(), (rect) => ({
						x: rect.x,
						y: rect.y,
						width: rect.width,
						height: rect.height,
					})),
				};
			};
			const natural = await page.evaluate(measure);
			let narrow = null;
			let narrowWidth = null;
			if (kind !== "table") {
				narrowWidth = natural.width - 1;
				await page.evaluate((width) => {
					document.querySelector("#text").style.width = `${width}px`;
				}, narrowWidth);
				narrow = await page.evaluate(measure);
			}
			rows.push({
				size,
				kind,
				html,
				htmlSha256: sha(html),
				fonts,
				natural,
				narrowWidth,
				narrow,
			});
		}
	}
	writeFileSync(
		values.out,
		`${JSON.stringify(
			{
				version: browser.version(),
				executableSha256,
				launchArgs,
				font: { path: fontPath.pathname, sha256: fontSha256 },
				driverSha256: sha(readFileSync(new URL(import.meta.url))),
				requests,
				rows,
			},
			null,
			2,
		)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
