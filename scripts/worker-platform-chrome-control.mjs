import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";

const args = process.argv.slice(2);
const get = (name) => args[args.indexOf(name) + 1];
if (!args.includes("--chrome") || !args.includes("--out") || !process.env.PLAYWRIGHT_CORE)
	throw Error("Pass --chrome, --out and PLAYWRIGHT_CORE");
const { chromium } = createRequire(import.meta.url)(process.env.PLAYWRIGHT_CORE);
const chrome = get("--chrome");
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const probe = "crates/turbo-dom-browser-env/src/worker_platform_probe.js";
const source = readFileSync(probe, "utf8");
const browser = await chromium.launch({
	executablePath: chrome,
	headless: true,
	args: ["--use-mock-keychain", "--password-store=basic"],
});
try {
	if (browser.version() !== "158.0.8127.88") throw Error("Unexpected Chrome version");
	const page = await browser.newPage();
	const result = await page.evaluate((source) => new Promise((resolve, reject) => {
        const url = URL.createObjectURL(new Blob(["try{postMessage(" + source + ")}catch(e){postMessage(JSON.stringify({error:e.message}))}"], { type: "text/javascript" }));
        const worker = new Worker(url);
        worker.onmessage = (event) => { worker.terminate(); URL.revokeObjectURL(url); resolve(JSON.parse(event.data)); };
        worker.onerror = (event) => { worker.terminate(); URL.revokeObjectURL(url); reject(Error(event.message)); };
    }), source);
	writeFileSync(get("--out"), JSON.stringify({
		version: browser.version(),
		executableSha256: sha(readFileSync(chrome)),
		probeSha256: sha(source),
		result,
	}, null, 2) + "\n", { flag: "wx" });
} finally {
	await browser.close();
}
