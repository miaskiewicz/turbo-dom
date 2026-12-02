// Re-record the existing auxiliary-window getter probe without touching old controls.
// Usage: node scripts/window-getters-stable-chrome-control.mjs --chrome PATH --out NEW.json
import { createHash } from "node:crypto";
import {
	createReadStream,
	lstatSync,
	readFileSync,
	writeFileSync,
} from "node:fs";
import { createRequire } from "node:module";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const root = fileURLToPath(new URL("../", import.meta.url));
const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out)
	throw Error("Pass --chrome and a new --out path");
const executablePath = resolve(values.chrome);
const out = resolve(values.out);
try {
	lstatSync(out);
	throw Error(`Refusing to overwrite ${out}`);
} catch (error) {
	if (error.code !== "ENOENT") throw error;
}
const pin = JSON.parse(
	readFileSync(resolve(root, "scripts/agent/chrome-oracle-pin.json"), "utf8"),
);
if (pin.channel !== "Stable") throw Error("Oracle pin is not Stable");
const hash = createHash("sha256");
for await (const chunk of createReadStream(executablePath)) hash.update(chunk);
const executableSha256 = hash.digest("hex");
if (executableSha256 !== pin.executable_sha256)
	throw Error("Chrome executable SHA-256 differs from pin");
const source = readFileSync(
	resolve(
		root,
		"crates/turbo-dom-browser-env/src/window_getter_receivers_probe.js",
	),
	"utf8",
);
const require = createRequire(import.meta.url);
const playwrightPath = process.env.PLAYWRIGHT_CORE || "playwright-core";
const { chromium } = require(playwrightPath);
const playwrightVersion = require(`${playwrightPath}/package.json`).version;
const deadline = setTimeout(() => {
	console.error("Window getter oracle exceeded 25 seconds");
	process.exit(2);
}, 25000);
let browser;
try {
	// Keep the historical getter control's default headless launch flags.
	browser = await chromium.launch({
		executablePath,
		headless: true,
		timeout: 10000,
	});
	const session = await browser.newBrowserCDPSession();
	const runtime = await session.send("Browser.getVersion");
	if (
		browser.version() !== pin.version ||
		runtime.product !== `Chrome/${pin.version}` ||
		runtime.jsVersion !== pin.v8_version
	) {
		throw Error(`Chrome runtime differs from pin: ${JSON.stringify(runtime)}`);
	}
	const page = await browser.newPage();
	const result = await page.evaluate(async (source) => {
		const frame = document.createElement("iframe");
		frame.srcdoc = "<!doctype html><body>child";
		const loaded = new Promise((resolve) => (frame.onload = resolve));
		document.body.append(frame);
		await loaded;
		const probe = (0, eval)(source)(frame.contentWindow);
		const live = probe.live;
		frame.remove();
		return { live, removed: probe.removed() };
	}, source);
	const report = {
		generator: "scripts/window-getters-stable-chrome-control.mjs",
		collectorSha256: createHash("sha256")
			.update(readFileSync(fileURLToPath(import.meta.url)))
			.digest("hex"),
		channel: pin.channel,
		platform: pin.platform,
		version: browser.version(),
		executablePath,
		executableSha256,
		runtime,
		playwright_core: playwrightVersion,
		launch: { headless: true, flags: [] },
		probeSha256: createHash("sha256").update(source).digest("hex"),
		result,
	};
	writeFileSync(out, `${JSON.stringify(report, null, 2)}\n`, { flag: "wx" });
	console.log(
		JSON.stringify({
			version: report.version,
			cases: result.live.length + result.removed.length,
			out,
		}),
	);
} finally {
	clearTimeout(deadline);
	if (browser) await browser.close();
}
