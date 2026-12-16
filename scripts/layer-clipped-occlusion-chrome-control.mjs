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
		["width", "80px"],
		["height", "80px"],
		["background-color", "blue"],
	];
	const selected = [
		["position", "absolute"],
		["left", "0px"],
		["top", "0px"],
		["width", "70px"],
		["height", "70px"],
		["background-color", "red"],
	];
	const base = [
		["position", "absolute"],
		["left", "10px"],
		["top", "10px"],
		["width", "40px"],
		["height", "40px"],
	];
	const fixtures = [
		{
			name: "rounded-overflow",
			root,
			selected,
			cover: [...base, ["overflow", "hidden"], ["border-radius", "20px"]],
			nested: true,
			points: [
				[30, 30],
				[11, 11],
				[45, 30],
				[55, 30],
			],
			covered: [true, false, true, false],
		},
		{
			name: "affine-solid",
			root,
			selected,
			cover: [
				["position", "absolute"],
				["left", "20px"],
				["top", "20px"],
				["width", "20px"],
				["height", "20px"],
				["background-color", "black"],
				["transform", "matrix(0.8,0.6,-0.6,0.8,0,0)"],
				["transform-origin", "0px 0px"],
			],
			nested: false,
			points: [
				[22, 33],
				[35, 21],
				[15, 30],
				[10, 22],
			],
			covered: [true, false, true, false],
		},
		{
			name: "affine-rounded-overflow",
			root,
			selected,
			cover: [
				...base,
				["overflow", "hidden"],
				["border-radius", "10px"],
				["transform", "matrix(1,0.25,0,1,0,0)"],
				["transform-origin", "0px 0px"],
			],
			nested: true,
			points: [
				[30, 40],
				[10, 12],
				[30, 65],
				[45, 35],
			],
			covered: [true, false, false, true],
		},
		{
			name: "rounded-solid",
			root,
			selected,
			cover: [
				...base,
				["background-color", "black"],
				["border-radius", "20px"],
			],
			nested: false,
			points: [
				[30, 30],
				[11, 11],
				[45, 30],
				[55, 30],
			],
			covered: [true, false, true, false],
		},
	];
	await page.setViewportSize({ width: 100, height: 100 });
	const cases = [];
	for (const fixture of fixtures) {
		const style = (pairs) => pairs.map(([k, v]) => `${k}:${v}`).join(";");
		const html = `<!doctype html><body style="margin:0;background:transparent"><div style="${style(fixture.root)}"><div id="selected" style="${style(fixture.selected)}"></div><div style="${style(fixture.cover)}">${fixture.nested ? '<div style="width:80px;height:80px;background-color:black"></div>' : ""}</div></div></body>`;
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
			points: fixture.points,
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
