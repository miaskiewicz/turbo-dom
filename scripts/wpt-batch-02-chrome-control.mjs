import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";
const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out) throw Error("Pass --chrome and --out");
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const root = new URL("../harness/dom-wpt/wpt-resources/", import.meta.url);
const manifestBytes = readFileSync(
	new URL("batch-02.resources-manifest.json", root),
);
const manifest = JSON.parse(manifestBytes);
const files = new Map(
	Object.entries(manifest.resources).map(([name, record]) => {
		const body = readFileSync(new URL(name, root));
		if (sha(body) !== record.sha256)
			throw Error(`WPT source hash mismatch: ${name}`);
		return [name, body];
	}),
);
const windowHtmlTemplate = (jsName) =>
	`<!doctype html>\n<meta charset=utf-8>\n<script src="/resources/testharness.js"></script>\n<script src="/resources/testharnessreport.js"></script>\n<script src="/${jsName}"></script>\n`;
const { chromium } = createRequire(import.meta.url)(
	process.env.PLAYWRIGHT_CORE,
);
const args = ["--use-mock-keychain", "--password-store=basic"];
const hook = `\nglobalThis.__wptBatch2 = null;
add_completion_callback((tests, status) => {
globalThis.__wptBatch2 = {status: {status: status.status, message: status.message},
tests: tests.map(t => ({name: t.name, status: t.status, message: t.message, stack: t.stack ?? null}))};
});\n`;
const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args,
});
const cases = [];
try {
	for (const entry of manifest.entries) {
		const page = await browser.newPage({
			viewport: { width: 1024, height: 768 },
		});
		const windowJsBase =
			entry.kind === "window-js" ? entry.url.replace(/^\//, "") : null;
		await page.route("**/*", async (route) => {
			const u = new URL(route.request().url());
			if (u.origin !== "https://wpt.test")
				return route.fulfill({ status: 404, body: "Not found" });
			const name = u.pathname.slice(1);
			if (entry.kind === "window-js" && name === windowJsBase) {
				return route.fulfill({
					status: 200,
					contentType: "text/html; charset=utf-8",
					body: windowHtmlTemplate(entry.source),
				});
			}
			const body = files.get(name);
			if (!body) return route.fulfill({ status: 404, body: "Not found" });
			const isHarness = name === "resources/testharness.js";
			return route.fulfill({
				status: 200,
				body: isHarness ? Buffer.concat([body, Buffer.from(hook)]) : body,
				contentType: name.endsWith(".js")
					? "text/javascript; charset=utf-8"
					: "text/html; charset=utf-8",
			});
		});
		const pageConsole = [];
		page.on("console", (msg) =>
			pageConsole.push({ type: msg.type(), text: msg.text() }),
		);
		const pageErrors = [];
		page.on("pageerror", (err) =>
			pageErrors.push({ name: err.name, message: err.message }),
		);
		let timedOut = false;
		let navError = null;
		try {
			await page.goto(`https://wpt.test${entry.url}`);
			await page.waitForFunction(() => globalThis.__wptBatch2, undefined, {
				timeout: 15000,
			});
		} catch (err) {
			if (err.message.includes("Timeout")) timedOut = true;
			else navError = { name: err.name, message: err.message };
		}
		let result = null;
		try {
			result = await page.evaluate(() => globalThis.__wptBatch2);
		} catch (err) {
			if (!navError) navError = { name: err.name, message: err.message };
		}
		cases.push({
			url: entry.url,
			source: entry.source,
			kind: entry.kind,
			sourceSha256: manifest.resources[entry.source].sha256,
			timedOut,
			navError,
			consoleMessages: pageConsole,
			pageErrors,
			harnessResult: result,
		});
		try {
			await page.close();
		} catch {
			/* page already gone */
		}
	}
	writeFileSync(
		values.out,
		`${JSON.stringify(
			{
				schema: "wpt-batch-02-chrome158-oracle-v1",
				browser: browser.version(),
				executableSha256: sha(readFileSync(values.chrome)),
				probeSha256: sha(readFileSync(new URL(import.meta.url))),
				manifestSha256: sha(manifestBytes),
				harnessSuffixSha256: sha(hook),
				wptRevision: manifest.revision,
				viewport: [1024, 768],
				args,
				cases,
			},
			null,
			2,
		)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
