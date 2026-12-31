// Batch-01 Chrome 158 independent oracle.
//
// Argv: --chrome <path> --playwright <path>
// stdin payload (JSON): { fixtureHtml, harness, report, inlineScripts }
// where inlineScripts = [{ name, source }, ...] AND harness/report are the
// raw testharness.js / testharnessreport.js sources (NOT patched).
//
// Launches headless Chrome via the repo-pinned 158 binary, injects
// testharness + testharnessreport as script tags, sets setup({output:false}),
// installs result + completion callbacks, writes the fixture body + inline
// scripts via setContent, waits for completion (or timeout), emits one JSON
// to stdout with raw subtest rows.
//
// The Chrome executable SHA-256 is verified against scripts/agent/chrome-oracle-pin.json
// before any launch. The Chrome version returned by Playwright is checked
// against the pin as well.
import { createHash } from "node:crypto";
import { readFileSync, realpathSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { createRequire } from "node:module";

const here = dirname(fileURLToPath(import.meta.url));
const args = process.argv.slice(2);
function flag(name) {
	const idx = args.indexOf(name);
	if (idx < 0 || !args[idx + 1]) throw Error(`missing ${name}`);
	return args[idx + 1];
}
const chromePath = realpathSync(flag("--chrome"));
const playwrightPath = realpathSync(flag("--playwright"));
const pin = JSON.parse(
	readFileSync(
		resolve(here, "../../scripts/agent/chrome-oracle-pin.json"),
		"utf8",
	),
);
const observedChromeSha = createHash("sha256")
	.update(readFileSync(chromePath))
	.digest("hex");
if (observedChromeSha !== pin.executable_sha256) {
	process.stdout.write(
		JSON.stringify({
			outcome: "harness-error",
			reason: "Chrome binary SHA mismatch",
			observedChromeSha,
			expectedChromeSha: pin.executable_sha256,
		}),
	);
	process.exit(0);
}

const req = createRequire(import.meta.url);
const { chromium } = req(playwrightPath);

const payload = JSON.parse(readFileSync(0, "utf8"));

function bodyWithoutScripts(html) {
	return html.replace(/<script\b[^>]*>[\s\S]*?<\/script\s*>/gi, "");
}

const browser = await chromium.launch({
	executablePath: chromePath,
	headless: true,
});
const chromeVersion = await browser.version();
if (chromeVersion !== pin.version) {
	await browser.close();
	process.stdout.write(
		JSON.stringify({
			outcome: "harness-error",
			reason: "Chrome version mismatch",
			observedChromeVersion: chromeVersion,
			expectedChromeVersion: pin.version,
		}),
	);
	process.exit(0);
}

const context = await browser.newContext();
const page = await context.newPage();
let result;
try {
	const body = bodyWithoutScripts(payload.fixtureHtml);
	await page.setContent(
		`<!doctype html><html><head><meta charset="utf-8"></head><body>${body}</body></html>`,
		{
			waitUntil: "domcontentloaded",
		},
	);
	if (payload.harness) await page.addScriptTag({ content: payload.harness });
	// Install callbacks BEFORE running the fixture inline scripts so the
	// generic testharness test() calls are captured.
	await page.addScriptTag({
		content:
			"setup({output:false});" +
			"window.__batch01__={rows:[],complete:null};" +
			"add_result_callback(t=>window.__batch01__.rows.push({name:t.name,status:t.status,message:t.message,stack:t.stack}));" +
			"add_completion_callback((tests,status)=>{window.__batch01__.complete={status:status.status,message:status.message};});",
	});
	if (payload.report) await page.addScriptTag({ content: payload.report });
	// Run fixture inline scripts in order.
	for (const s of payload.inlineScripts) {
		try {
			if (!s.source) continue;
			await page.addScriptTag({ content: s.source });
		} catch (error) {
			// Script syntax or load error — testharness normally surfaces these as
			// window.onerror -> testharness note. Record raw.
			await page.evaluate(
				({ name, msg }) => {
					window.__batch01__.rows.push({
						name: `__inline_script_error__:${name}`,
						status: 3,
						message: msg,
					});
				},
				{ name: s.name, msg: String(error?.message || error) },
			);
		}
	}
	await page.evaluate(() => window.dispatchEvent(new Event("load")));
	await page
		.waitForFunction(() => window.__batch01__.complete !== null, null, {
			timeout: 15000,
		})
		.catch(() => {});
	result = await page.evaluate(() => ({
		rows: window.__batch01__.rows,
		complete: window.__batch01__.complete,
	}));
} finally {
	await page.close();
	await context.close();
	await browser.close();
}

process.stdout.write(
	JSON.stringify({
		outcome: result.complete ? "complete" : "timeout",
		chromeVersion,
		chromeSha256: observedChromeSha,
		results: result.rows,
		complete: result.complete,
	}),
);
