import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
const args = process.argv.slice(2);
const arg = (name) => args[args.indexOf(name) + 1];
if (
	!args.includes("--chrome") ||
	!args.includes("--out") ||
	!process.env.PLAYWRIGHT_CORE
)
	throw Error("Pass --chrome, --out and PLAYWRIGHT_CORE");
const { chromium } = createRequire(import.meta.url)(
	process.env.PLAYWRIGHT_CORE,
);
const executable = arg("--chrome");
const executableSha256 = createHash("sha256")
	.update(readFileSync(executable))
	.digest("hex");
if (
	executableSha256 !==
	"61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
)
	throw Error("Unreviewed Chrome binary");
const launchArgs = ["--use-mock-keychain", "--password-store=basic"];
const browser = await chromium.launch({
	executablePath: executable,
	headless: true,
	args: launchArgs,
});
try {
	if ((await browser.version()) !== "158.0.8127.88")
		throw Error("Chrome version mismatch");
	const page = await browser.newPage({
		viewport: { width: 300, height: 300 },
		deviceScaleFactor: 1,
	});
	const root = [
		["position", "relative"],
		["width", "60px"],
		["height", "40px"],
		["background-color", "blue"],
	];
	const selected = [
		["position", "absolute"],
		["left", "0px"],
		["top", "0px"],
		["width", "30px"],
		["height", "30px"],
		["background-color", "red"],
	];
	const cover = [
		["position", "absolute"],
		["left", "0px"],
		["top", "0px"],
		["width", "20px"],
		["height", "30px"],
		["background-color", "black"],
	];
	const alphaSelected = selected.map(([k, v]) => [
		k,
		k === "background-color" ? "rgba(255,0,0,0.5)" : v,
	]);
	const fixtures = [
		{
			name: "translucent-selected",
			root,
			selected: alphaSelected,
			cover: [...cover, ["border-radius", "5px"]],
			after: null,
			covered: [true, false, false],
		},
		{
			name: "translucent-after-opaque",
			root,
			selected: alphaSelected,
			cover,
			after: cover.map(([k, v]) => [
				k,
				k === "background-color" ? "rgba(0,255,0,0.5)" : v,
			]),
			covered: [true, false, false],
		},
		{
			name: "translucent-cover-only",
			root,
			selected: alphaSelected,
			cover: cover.map(([k, v]) => [
				k,
				k === "background-color" ? "rgba(0,0,0,0.5)" : v,
			]),
			after: null,
			covered: [false, false, false],
		},
		{
			name: "same-color-translucent",
			root: root.map(([k, v]) => [k, k === "background-color" ? "red" : v]),
			selected: alphaSelected,
			cover: null,
			after: null,
			covered: [false, false, false],
		},
		{
			name: "rounded-alpha-is-not-opaque",
			root,
			selected: alphaSelected,
			cover: cover.map(([k, v]) => [
				k,
				k === "background-color" ? "rgba(0,0,0,0.99)" : v,
			]),
			after: cover.map(([k, v]) => [
				k,
				k === "background-color" ? "rgba(0,0,0,0.99)" : v,
			]),
			covered: [false, false, false],
		},
	];

	await page.setViewportSize({ width: 100, height: 100 });
	const cases = [];
	for (const fixture of fixtures) {
		const style = (pairs) => pairs.map(([k, v]) => `${k}:${v}`).join(";");
		const html = `<!doctype html><body style="margin:0;background:transparent"><div style="${style(fixture.root)}"><div id="selected" style="${style(fixture.selected)}"></div>${fixture.cover ? `<div style="${style(fixture.cover)}"></div>` : ""}${fixture.after ? `<div style="${style(fixture.after)}"></div>` : ""}</div></body>`;
		await page.setContent(html);
		const full = await page.screenshot({
			omitBackground: true,
			animations: "disabled",
		});
		await page
			.locator("#selected")
			.evaluate((node) => (node.style.visibility = "hidden"));
		const without = await page.screenshot({
			omitBackground: true,
			animations: "disabled",
		});
		cases.push({
			...fixture,
			html,
			points: [
				[5, 5],
				[25, 5],
				[45, 5],
			],
			full: Array.from(full),
			without: Array.from(without),
			fullSha256: createHash("sha256").update(full).digest("hex"),
			withoutSha256: createHash("sha256").update(without).digest("hex"),
		});
	}
	writeFileSync(
		arg("--out"),
		JSON.stringify(
			{
				version: await browser.version(),
				executableSha256,
				sourceSha256: createHash("sha256")
					.update(readFileSync(new URL(import.meta.url)))
					.digest("hex"),
				viewport: { width: 100, height: 100 },
				deviceScaleFactor: 1,
				launchArgs,
				cases,
			},
			null,
			2,
		) + "\n",
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
