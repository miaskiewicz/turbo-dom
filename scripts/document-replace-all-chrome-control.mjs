import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { resolve } from "node:path";

const args = process.argv.slice(2);
const option = (name) => {
	const index = args.indexOf(name);
	return index < 0 ? undefined : args[index + 1];
};
const executablePath = option("--chrome");
const out = option("--out");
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
	const observed = await page.evaluate(() =>
		["element", "fragment", "doctype"].map((kind) => {
			const doc = document.implementation.createHTMLDocument("old");
			const old = doc.documentElement;
			let node;
			if (kind === "doctype")
				node = doc.implementation.createDocumentType("html", "", "");
			else {
				node = doc.createElement("replacement");
				if (kind === "fragment") {
					const fragment = doc.createDocumentFragment();
					fragment.appendChild(node);
					node = fragment;
				}
			}
			let error = null;
			try {
				doc.replaceChildren(node);
			} catch (caught) {
				error = caught.name;
			}
			return {
				kind,
				error,
				children: Array.from(doc.childNodes, (child) => child.nodeType),
				oldRetained: old.parentNode === doc,
			};
		}),
	);
	const report = {
		schema: 1,
		chromeVersion: browser.version(),
		chromeExecutableSha256: executableSha,
		collector: {
			path: "scripts/document-replace-all-chrome-control.mjs",
			sha256: sha(readFileSync(new URL(import.meta.url))),
		},
		launch: { headless: launch.headless, args: launch.args },
		controls: [
			{
				id: "replace-all-validity",
				test: { kind: "direct", id: "document-replace-all-validity" },
				standardExpected: ["element", "fragment", "doctype"].map((kind) => ({
					kind,
					error: null,
					children: [kind === "doctype" ? 10 : 1],
					oldRetained: false,
				})),
				chromeObserved: observed,
			},
		],
	};
	writeFileSync(out, JSON.stringify(report, null, 2) + "\n", { flag: "wx" });
} finally {
	await browser.close();
}
