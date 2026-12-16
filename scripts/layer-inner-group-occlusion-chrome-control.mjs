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
	const style = (pairs) => pairs.map(([k, v]) => `${k}:${v}`).join(";");
	const node = (style, children = [], selected = false) => ({
		style,
		children,
		selected,
	});
	const root = [
		["position", "relative"],
		["width", "60px"],
		["height", "40px"],
		["background-color", "blue"],
	];
	const box = [
		["position", "absolute"],
		["left", "0px"],
		["top", "0px"],
		["width", "30px"],
		["height", "30px"],
	];
	const selected = node([...box, ["background-color", "red"]], [], true);
	const cover = node([
		...box,
		["width", "20px"],
		["background-color", "black"],
	]);
	const group = (opacity, children) =>
		node([...box, ["opacity", opacity]], children);
	const fixtures = [
		{
			name: "shared-half-group",
			tree: node(root, [group("0.5", [selected, cover])]),
			selectedPath: [0, 0, 0],
			covered: [true, false, false],
		},
		{
			name: "shared-root-opacity",
			tree: node([...root, ["opacity", "0.5"]], [selected, cover]),
			selectedPath: [0, 0],
			covered: [true, false, false],
		},
		{
			name: "nested-shared-groups",
			tree: node(root, [group("0.5", [group("0.5", [selected, cover])])]),
			selectedPath: [0, 0, 0, 0],
			covered: [true, false, false],
		},
		{
			name: "deeper-selected-group-composited",
			tree: node(root, [group("0.5", [group("0.5", [selected]), cover])]),
			selectedPath: [0, 0, 0, 0],
			covered: [true, false, false],
		},
		{
			name: "different-nearopaque-cover-group",
			tree: node(root, [group("0.5", [selected, group("0.9999", [cover])])]),
			selectedPath: [0, 0, 0],
			covered: [false, false, false],
		},
	];

	const render = (node) =>
		`<div ${node.selected ? 'id="selected"' : ""} style="${style(node.style)}">${node.children.map(render).join("")}</div>`;
	await page.setViewportSize({ width: 100, height: 100 });
	const cases = [];
	for (const fixture of fixtures) {
		const html = `<!doctype html><body style="margin:0;background:transparent">${render(fixture.tree)}</body>`;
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
