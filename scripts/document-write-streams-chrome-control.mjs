#!/usr/bin/env node
// Chrome-158 control for `document.write` / `document.writeln` incremental
// parsing (turbo-dom#673 document-write slice).
//
// Each case replays a fixed sequence of `document.open()` -> `document.write(...)`
// -> `document.close()` calls through a real Chrome 158 parser and captures the
// final html5lib-format tree dump of the resulting document. The test
// `document_write_streams_chrome158.rs` feeds the same chunks through
// `DocumentStream::{write,close}` and asserts byte-exact equality.
//
// Usage: node scripts/document-write-streams-chrome-control.mjs --chrome PATH --out NEW.json
import { createHash } from "node:crypto";
import { lstatSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { parseArgs } from "node:util";

const root = fileURLToPath(new URL("../", import.meta.url));
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
async function main() {
	const { values } = parseArgs({
		options: { chrome: { type: "string" }, out: { type: "string" } },
	});
	if (!values.chrome || !values.out || !process.env.PLAYWRIGHT_CORE)
		throw Error("require --chrome, new --out and PLAYWRIGHT_CORE");
	try {
		lstatSync(values.out);
		throw Error("refusing existing output");
	} catch (error) {
		if (error.code !== "ENOENT") throw error;
	}
	const pin = JSON.parse(
		readFileSync(resolve(root, "scripts/agent/chrome-oracle-pin.json")),
	);
	const executablePath = resolve(values.chrome),
		binary = readFileSync(executablePath);
	if (
		pin.channel !== "Stable" ||
		pin.platform !== "mac-arm64" ||
		sha(binary) !== pin.executable_sha256
	)
		throw Error("binary or Stable pin mismatch");
	const probePath = resolve(
		root,
		"scripts/document-write-streams-chrome-probe.js",
	);
	const source = readFileSync(probePath),
		collectorSha256 = sha(readFileSync(new URL(import.meta.url)));
	const require = createRequire(import.meta.url),
		{ chromium } = require(process.env.PLAYWRIGHT_CORE);
	const playwright = require(
		resolve(process.env.PLAYWRIGHT_CORE, "package.json"),
	).version;
	const flags = [
		"--use-mock-keychain",
		"--password-store=basic",
		"--disable-background-networking",
	];
	const browser = await chromium.launch({
		executablePath,
		headless: true,
		args: flags,
	});
	try {
		const runtime = await (await browser.newBrowserCDPSession()).send(
			"Browser.getVersion",
		);
		if (
			browser.version() !== pin.version ||
			runtime.product !== `Chrome/${pin.version}` ||
			runtime.jsVersion !== pin.v8_version
		)
			throw Error("Chrome runtime mismatch");
		const page = await browser.newPage();
		await page.route("**/*", (route) => route.abort());
		const result = await page.evaluate(
			(text) => (0, eval)(text)(),
			source.toString(),
		);
		if (!Array.isArray(result) || result.length < 12)
			throw Error("incomplete probe result");
		if (
			sha(readFileSync(new URL(import.meta.url))) !== collectorSha256 ||
			sha(readFileSync(probePath)) !== sha(source) ||
			sha(readFileSync(executablePath)) !== pin.executable_sha256
		)
			throw Error("source or binary changed during recording");
		const report = {
			schema: 1,
			generator: "scripts/document-write-streams-chrome-control.mjs",
			collectorSha256,
			probeSha256: sha(source),
			channel: pin.channel,
			platform: pin.platform,
			version: pin.version,
			executablePath,
			executableSha256: sha(binary),
			runtime,
			playwright,
			launch: { headless: true, flags },
			context:
				"document.open() + document.write/writeln chunks + document.close(); scripting on",
			capturedAt: new Date().toISOString(),
			result,
		};
		writeFileSync(resolve(values.out), `${JSON.stringify(report, null, 2)}\n`, {
			flag: "wx",
		});
	} finally {
		await browser.close();
	}
}
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href)
	main().catch((error) => {
		console.error(String(error));
		process.exitCode = 1;
	});
