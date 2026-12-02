import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const repo = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const { values } = parseArgs({
	options: {
		chrome: { type: "string" },
		out: { type: "string" },
		jsdom: { type: "string" },
	},
});
if (!values.chrome)
	throw new Error(
		"--chrome must name the independently verified Stable executable",
	);
const require = createRequire(import.meta.url);
const { chromium } = require(
	process.env.PLAYWRIGHT_CORE ||
		resolve(repo, "../turbo-surf/node_modules/playwright-core"),
);
const source = readFileSync(
	join(repo, "crates/turbo-dom-browser-env/src/document_stream_probe.js"),
	"utf8",
);
const probeSha256 = createHash("sha256").update(source).digest("hex");
const output = resolve(
	values.out ||
		join(
			repo,
			"crates/turbo-dom-browser-env/src/document_stream_chrome158.json",
		),
);
const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args: ["--use-mock-keychain", "--password-store=basic"],
});
try {
	const page = await browser.newPage();
	await page.goto("about:blank");
	const pageErrors = [];
	page.on("pageerror", (error) => pageErrors.push(error.message));
	const result = await page.evaluate(source);
	writeFileSync(
		output,
		`${JSON.stringify({ browser: browser.version(), probeSha256, result, pageErrors }, null, 2)}\n`,
	);
} finally {
	await browser.close();
}
if (values.jsdom) {
	const { JSDOM } = require(values.jsdom);
	const dom = new JSDOM("<!doctype html><body></body>", {
		url: "about:blank",
		runScripts: "dangerously",
	});
	try {
		let result;
		try {
			result = dom.window.eval(source);
		} catch (error) {
			result = { error: error.name, message: error.message };
		}
		writeFileSync(
			`${output}.jsdom.json`,
			`${JSON.stringify({ jsdomVersion: require(join(values.jsdom, "package.json")).version, probeSha256, result }, null, 2)}\n`,
		);
	} finally {
		dom.window.close();
	}
}
