import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
const args = process.argv.slice(2),
	arg = (name) => args[args.indexOf(name) + 1];
if (
	!args.includes("--chrome") ||
	!args.includes("--out") ||
	!process.env.PLAYWRIGHT_CORE
)
	throw new Error("Pass --chrome PATH, --out PATH and PLAYWRIGHT_CORE");
const require = createRequire(import.meta.url),
	{ chromium } = require(process.env.PLAYWRIGHT_CORE);
const server = createServer((req, res) => {
	res.setHeader(
		"content-type",
		req.url === "/doc.xml" ? "application/xml" : "text/html",
	);
	res.end(req.url === "/doc.xml" ? "<root/>" : "<!doctype html><body></body>");
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const launchArgs = ["--use-mock-keychain", "--password-store=basic"];
const browser = await chromium.launch({
	executablePath: arg("--chrome"),
	headless: true,
	args: launchArgs,
});
try {
	const page = await browser.newPage();
	await page.goto(`http://127.0.0.1:${server.address().port}/`);
	const result = await page.evaluate(async () => {
		const frame = document.createElement("iframe");
		frame.src = "/doc.xml";
		document.body.append(frame);
		await new Promise((resolve) => (frame.onload = resolve));
		const parent = document.createElement("div"),
			html = "http://www.w3.org/1999/xhtml";
		const nodes = [
			document.createElementNS(html, "a"),
			document.createElementNS(html, "A"),
			document.createElementNS(null, "a"),
			document.createElementNS(null, "A"),
		];
		parent.append(...nodes);
		const list = parent.getElementsByTagName("A");
		const indices = (l) => Array.from(l, (node) => nodes.indexOf(node));
		const before = indices(list);
		frame.contentDocument.documentElement.append(parent);
		const old = indices(list),
			freshList = parent.getElementsByTagName("A"),
			fresh = indices(freshList);
		parent.append(...nodes);
		return {
			before,
			old,
			fresh,
			oldAfterMutation: indices(list),
			freshAfterMutation: indices(freshList),
			sameList: list === freshList,
		};
	});
	const probeSha256 = createHash("sha256")
		.update(readFileSync(fileURLToPath(import.meta.url)))
		.digest("hex");
	writeFileSync(
		arg("--out"),
		`${JSON.stringify({ browser: await browser.version(), platform: process.platform, architecture: process.arch, launchArgs, probeSha256, result }, null, 2)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
	server.close();
}
