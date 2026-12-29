import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";
const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out) throw Error("Pass --chrome and --out");
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const root = new URL(
	"../crates/turbo-dom-layout/tests/fixtures/wpt-hit-query/",
	import.meta.url,
);
const manifestBytes = readFileSync(new URL("manifest.json", root));
const manifest = JSON.parse(manifestBytes);
const files = new Map(
	Object.entries(manifest.resources).map(([name, record]) => {
		const body = readFileSync(new URL(name, root));
		if (sha(body) !== record.sha256)
			throw Error(`WPT source hash mismatch: ${name}`);
		return [name, body];
	}),
);
const { chromium } = createRequire(import.meta.url)(
	process.env.PLAYWRIGHT_CORE,
);
const args = ["--use-mock-keychain", "--password-store=basic"];
const hook = `\nglobalThis.__hitWpt = null;
add_completion_callback((tests, status) => {
globalThis.__hitWpt = {status: {status: status.status, message: status.message},
tests: tests.map(t => ({name: t.name, status: t.status, message: t.message}))};
});\n`;
const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args,
});
try {
	const cases = [];
	for (const dpr of [1, 2]) {
		const page = await browser.newPage({
			viewport: { width: 800, height: 600 },
			deviceScaleFactor: dpr,
		});
		await page.route("**/*", async (route) => {
			const url = new URL(route.request().url());
			const name = url.pathname.slice(1),
				body = files.get(name);
			if (url.origin !== "https://wpt.test" || !body)
				return route.fulfill({ status: 404, body: "Not found" });
			return route.fulfill({
				status: 200,
				body:
					name === "resources/testharness.js"
						? Buffer.concat([body, Buffer.from(hook)])
						: body,
				contentType: name.endsWith(".js") ? "text/javascript" : "text/html",
			});
		});
		for (const name of files.keys()) {
			if (!name.endsWith(".html")) continue;
			await page.goto(`https://wpt.test/${name}`);
			await page.waitForFunction(() => globalThis.__hitWpt, undefined, {
				timeout: 5000,
			});
			const result = await page.evaluate(() => globalThis.__hitWpt);
			cases.push({
				name,
				dpr,
				sourceSha256: manifest.resources[name].sha256,
				...result,
			});
		}
		await page.close();
	}
	writeFileSync(
		values.out,
		`${JSON.stringify({ browser: browser.version(), executableSha256: sha(readFileSync(values.chrome)), probeSha256: sha(readFileSync(new URL(import.meta.url))), manifestSha256: sha(manifestBytes), harnessSuffixSha256: sha(hook), viewport: [800, 600], args, cases }, null, 2)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
