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
	const fixtures = [
		{
			name: "clipped-opaque",
			root: [
				["position", "relative"],
				["width", "20px"],
				["height", "30px"],
				["overflow", "hidden"],
			],
			child: [
				["width", "30px"],
				["height", "30px"],
				["background-color", "red"],
			],
		},
		{
			name: "group-opacity",
			root: [
				["position", "relative"],
				["width", "60px"],
				["height", "40px"],
				["opacity", "0.5"],
			],
			child: [
				["width", "30px"],
				["height", "30px"],
				["background-color", "red"],
			],
		},
		{
			name: "empty-transparent",
			root: [
				["width", "60px"],
				["height", "40px"],
			],
			child: [
				["width", "30px"],
				["height", "30px"],
			],
		},
	];
	const cases = [];
	await page.setViewportSize({ width: 100, height: 100 });
	for (const fixture of fixtures) {
		const style = (pairs) =>
			pairs.map(([key, value]) => `${key}:${value}`).join(";");
		const html = `<!doctype html><body style="margin:0;background:transparent"><div style="${style(fixture.root)}"><div style="${style(fixture.child)}"></div></div></body>`;
		await page.setContent(html);
		const png = await page.screenshot({
			omitBackground: true,
			animations: "disabled",
		});
		cases.push({
			...fixture,
			html,
			png: Array.from(png),
			pngSha256: createHash("sha256").update(png).digest("hex"),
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
