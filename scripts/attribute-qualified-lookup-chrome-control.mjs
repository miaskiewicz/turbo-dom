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
	const matrix = await page.evaluate(() => {
		const out = [];
		for (const prefix of ["", "p:"])
			for (const plainFirst of [false, true])
				for (const method of ["read", "node", "set", "remove"]) {
					const element = document.createElement("div"),
						name = prefix + "x";
					const foreign = () =>
						element.setAttributeNS("urn:a", name, "namespaced");
					const plain = () => {
						const attr = document.createAttribute(name);
						attr.value = "plain";
						element.setAttributeNode(attr);
					};
					if (plainFirst) {
						plain();
						foreign();
					} else {
						foreign();
						plain();
					}
					let result = null;
					if (method === "read") result = element.getAttribute(name);
					if (method === "node")
						result = element.getAttributeNode(name).namespaceURI;
					if (method === "set") element.setAttribute(name, "changed");
					if (method === "remove") element.removeAttribute(name);
					out.push({
						prefix,
						plainFirst,
						method,
						result,
						attributes: Array.from(element.attributes, (attr) => [
							attr.namespaceURI,
							attr.value,
						]),
					});
				}
		return out;
	});
	const priority = matrix.find(
		(row) => row.prefix === "p:" && !row.plainFirst && row.method === "read",
	);
	const report = {
		schema: 1,
		chromeVersion: browser.version(),
		chromeExecutableSha256: executableSha,
		collector: {
			path: "scripts/attribute-qualified-lookup-chrome-control.mjs",
			sha256: sha(readFileSync(new URL(import.meta.url))),
		},
		launch: { headless: launch.headless, args: launch.args },
		controls: [
			{
				id: "attribute-null-namespace-priority",
				test: { kind: "direct", id: "attribute-null-namespace-priority" },
				standardExpected: { value: "namespaced" },
				chromeObserved: { value: priority.result },
			},
		],
		matrix,
	};
	writeFileSync(out, JSON.stringify(report, null, 2) + "\n", { flag: "wx" });
} finally {
	await browser.close();
}
