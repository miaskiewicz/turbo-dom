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
	const scene = (clip, transform = "none") =>
		`<!doctype html><body style="margin:0"><div id="parent" style="position:absolute;left:50px;top:40px;width:100px;height:100px;clip-path:${clip};transform:${transform};transform-origin:0 0"><div id="t" style="position:absolute;left:0;top:0;width:100px;height:100px;z-index:999"></div></div></body>`;
	const holePoints = [
		[60, 50],
		[100, 90],
		[130, 120],
		[70, 90],
		[100, 60],
		[130, 90],
	];
	const fixtures = [
		{
			name: "reflected-concave-polygon",
			clip: "polygon(0 0,100% 0,100% 30%,30% 30%,30% 100%,0 100%)",
			transform: "matrix(-1,0,0,1,100,0)",
			points: [
				[140, 50],
				[70, 50],
				[140, 120],
				[70, 120],
				[100, 90],
				[130, 90],
			],
		},
		{
			name: "evenodd-compound-hole",
			clip: "path(evenodd, 'M0 0 H100 V100 H0 Z M30 30 H70 V70 H30 Z')",
			points: holePoints,
		},
		{
			name: "nonzero-same-winding",
			clip: "path(nonzero, 'M0 0 H100 V100 H0 Z M30 30 H70 V70 H30 Z')",
			points: holePoints,
		},
		{
			name: "nonzero-reversed-hole",
			clip: "path(nonzero, 'M0 0 H100 V100 H0 Z M30 30 V70 H70 V30 Z')",
			points: holePoints,
		},
	].map((fixture) => ({
		...fixture,
		html: scene(fixture.clip, fixture.transform),
	}));
	const results = [];
	for (const fixture of fixtures) {
		await page.setContent(fixture.html);
		const result = await page.evaluate((points) => {
			const parent = document.querySelector("#parent"),
				target = document.querySelector("#t"),
				rect = target.getBoundingClientRect();
			return {
				compatMode: document.compatMode,
				rootScroll: [scrollX, scrollY],
				elementOffsets: Array.from(document.querySelectorAll("*"), (e) => [
					e.scrollLeft,
					e.scrollTop,
				]),
				clipPath: getComputedStyle(parent).clipPath,
				targetRect: [rect.x, rect.y, rect.width, rect.height],
				samples: points.map((point) => ({
					point,
					hits: document
						.elementsFromPoint(...point)
						.map((e) => e.id || e.tagName),
				})),
			};
		}, fixture.points);
		results.push({ ...fixture, result });
	}

	writeFileSync(
		arg("--out"),
		JSON.stringify(
			{
				browser: await browser.version(),
				executableSha256,
				probeSha256: createHash("sha256")
					.update(readFileSync(new URL(import.meta.url)))
					.digest("hex"),
				viewport: [300, 300],
				deviceScaleFactor: 1,
				launchArgs,
				results,
			},
			null,
			2,
		) + "\n",
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
