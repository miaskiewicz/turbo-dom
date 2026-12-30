// Chrome 158 OffscreenCanvas pixel readback + convertToBlob control
// (turbo-dom#673). Runs the in-tree probe
// `crates/turbo-dom-browser-env/src/offscreen_canvas_readback_probe.js`
// verbatim against pinned Chrome 158, SHA-pins the probe source, and writes
// {version, executableSha256, probeSha256, result} — the fixture shape the
// Rust test parses alongside the existing offscreen_canvas_chrome158.json.
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { resolve } from "node:path";
import { parseArgs } from "node:util";

const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
const executablePath = values.chrome;
const out = values.out;
if (!executablePath || !out) throw Error("Pass --chrome PATH --out NEW_FILE");
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const executableSha = sha(readFileSync(executablePath));
if (
	executableSha !==
	"61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
)
	throw Error("Chrome executable pin mismatch");
const require = process.env.PLAYWRIGHT_CORE_PATH
	? createRequire(resolve(process.env.PLAYWRIGHT_CORE_PATH, "package.json"))
	: createRequire(import.meta.url);
const { chromium } = require("playwright-core");
const probePath = resolve(
	new URL(import.meta.url).pathname,
	"../..",
	"crates/turbo-dom-browser-env/src/offscreen_canvas_readback_probe.js",
);
const probeSource = readFileSync(probePath, "utf8");
const probeSha = sha(probeSource);
const launch = {
	executablePath,
	headless: true,
	args: ["--use-mock-keychain", "--password-store=basic"],
};
const browser = await chromium.launch(launch);
try {
	if (browser.version() !== "158.0.8127.88")
		throw Error("Chrome version pin mismatch");
	const page = await browser.newPage();
	const encoded = await page.evaluate(probeSource);
	const result = JSON.parse(encoded);
	const report = {
		about:
			"Chrome 158 OffscreenCanvas pixel readback: getImageData variants, transferToImageBitmap round-trip, and convertToBlob('image/png').",
		version: "158.0.8127.88",
		executableSha256: executableSha,
		probeSha256: probeSha,
		result,
	};
	writeFileSync(out, `${JSON.stringify(report, null, 2)}\n`, { flag: "wx" });
} finally {
	await browser.close();
}
