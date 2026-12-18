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
	const html =
		"<!doctype html><body style='margin:0'><div id=t style='font-family:Arial;font-size:20px;color:rgb(17,34,51);text-transform:uppercase'>a  b</div><ol><li id=i>item</li></ol><div style='display:none'>gone</div>";
	await page.setContent(html);
	const result = await page.evaluate(() => {
		const target = document.querySelector("#t"),
			style = getComputedStyle(target);
		return {
			raw: target.textContent,
			rendered: target.innerText,
			fontSize: style.fontSize,
			color: style.color,
			textTransform: style.textTransform,
			bodyRendered: document.body.innerText,
			markerContent: getComputedStyle(document.querySelector("#i"), "::marker")
				.content,
		};
	});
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
				html,
				result,
			},
			null,
			2,
		) + "\n",
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
