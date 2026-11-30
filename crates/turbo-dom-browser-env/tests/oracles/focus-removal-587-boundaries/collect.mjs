// Explicit Stable Chrome recording contract; never overwrites a receipt.
import { createHash } from "node:crypto";
import { createReadStream, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const here = dirname(fileURLToPath(import.meta.url));
const { values } = parseArgs({
	options: {
		chrome: { type: "string" },
		out: { type: "string" },
		pin: { type: "string" },
	},
});
if (!values.chrome || !values.out) throw Error("Pass --chrome and --out");
const pinPath =
	values.pin ||
	resolve(here, "../../../../../scripts/agent/chrome-oracle-pin.json");
if (process.platform !== "darwin" || process.arch !== "arm64")
	throw Error("Reviewed platform is mac-arm64");
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const sources = Object.fromEntries(
	["probe.js", "cases.json", "collect.mjs"].map((name) => [
		name,
		readFileSync(join(here, name), "utf8"),
	]),
);
const manifest = JSON.parse(
	readFileSync(join(here, "source-sha256.json"), "utf8"),
);
for (const [name, bytes] of Object.entries(sources)) {
	if (sha(bytes) !== manifest[name]) throw Error(`Review source hash: ${name}`);
}
const pinBytes = readFileSync(resolve(pinPath), "utf8");
const pin = JSON.parse(pinBytes);
const metadataUrl =
	"https://googlechromelabs.github.io/chrome-for-testing/last-known-good-versions.json";
const response = await fetch(metadataUrl, {
	signal: AbortSignal.timeout(15000),
	cache: "no-store",
});
if (!response.ok) throw Error(`Official metadata HTTP ${response.status}`);
const metadataBytes = await response.text();
const metadata = JSON.parse(metadataBytes);
if (
	pin.channel !== "Stable" ||
	pin.platform !== "mac-arm64" ||
	metadata.channels?.Stable?.version !== pin.version
) {
	throw Error(
		"Reviewed pin does not match fresh official desktop Stable; review pin before recording",
	);
}
const hash = createHash("sha256");
for await (const chunk of createReadStream(resolve(values.chrome)))
	hash.update(chunk);
const executableSha256 = hash.digest("hex");
if (executableSha256 !== pin.executable_sha256)
	throw Error("Executable hash does not match reviewed pin");
const packagePath = process.env.PLAYWRIGHT_CORE;
if (!packagePath) throw Error("Set PLAYWRIGHT_CORE to reviewed local package");
const require = createRequire(import.meta.url);
const { chromium } = require(packagePath);
const playwrightVersion = require(join(packagePath, "package.json")).version;
const launchArgs = ["--use-mock-keychain", "--password-store=basic"];
const browser = await chromium.launch({
	executablePath: resolve(values.chrome),
	headless: true,
	args: launchArgs,
});
try {
	const cases = {};
	let runtime;
	for (const name of JSON.parse(sources["cases.json"])) {
		const page = await browser.newPage();
		try {
			await page.route("**/*", (route) => route.abort());
			const cdp = await page.context().newCDPSession(page);
			runtime = await cdp.send("Browser.getVersion");
			if (
				browser.version() !== pin.version ||
				runtime.product !== `Chrome/${pin.version}` ||
				runtime.jsVersion !== pin.v8_version
			) {
				throw Error("Runtime identity differs from reviewed pin");
			}
			let watchdog;
			try {
				cases[name] = await Promise.race([
					page.evaluate(`(${sources["probe.js"]})(${JSON.stringify(name)})`),
					new Promise((_, reject) => {
						watchdog = setTimeout(
							() => reject(Error(`Probe timed out: ${name}`)),
							15000,
						);
					}),
				]);
			} finally {
				clearTimeout(watchdog);
			}
			if (cases[name]?.name !== name) throw Error(`Missing case ${name}`);
			// Do not infer event counts/order here. The whole observation is reference data.
		} finally {
			await page.close();
		}
	}
	writeFileSync(
		resolve(values.out),
		`${JSON.stringify(
			{
				schema: 1,
				capturedAtUtc: new Date().toISOString(),
				channel: "Stable",
				platform: "darwin-arm64",
				browser: browser.version(),
				v8: runtime.jsVersion,
				product: runtime.product,
				executableSha256,
				headless: true,
				launchArgs,
				playwrightVersion,
				metadataUrl,
				metadata: JSON.parse(metadataBytes),
				metadataSha256: sha(metadataBytes),
				pinSha256: sha(pinBytes),
				sources: manifest,
				result: { cases },
			},
			null,
			2,
		)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
