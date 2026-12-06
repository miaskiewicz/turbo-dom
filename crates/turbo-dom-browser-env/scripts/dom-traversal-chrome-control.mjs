// Capture the committed DOM-traversal probe (src/dom_traversal_probe.js) in an independently
// installed Chrome over raw CDP and write src/dom_traversal_chrome158.json (NodeIterator,
// TreeWalker, NodeFilter surface + behavior, gap/traversal). Self-contained: launches Chrome
// by --chrome path with a fresh temporary profile and no experimental flags, attaches CDP and
// evaluates the probe in an about:blank document (the binding's default document context).
//
// Three realms must agree: the probe itself cross-checks a main document against a child
// about:blank iframe (its `realmsAgree` field), and this collector evaluates it in two
// independent top-level about:blank targets and requires byte-identical results. Node 22+
// (global WebSocket/fetch) is required.
//
//   node dom-traversal-chrome-control.mjs --chrome "/path/to/Google Chrome" \
//     --probe ../src/dom_traversal_probe.js --out ../src/dom_traversal_chrome158.json
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { parseArgs } from "node:util";

const { values } = parseArgs({
	options: {
		chrome: { type: "string" },
		probe: { type: "string" },
		out: { type: "string" },
	},
});
if (!values.chrome || !values.probe || !values.out)
	throw Error("Pass --chrome <path> --probe dom_traversal_probe.js --out dom_traversal_chrome158.json");
const chrome = resolve(values.chrome), probePath = resolve(values.probe), outPath = resolve(values.out);
const sha = (path) => createHash("sha256").update(readFileSync(path)).digest("hex");
const expression = readFileSync(probePath, "utf8");
const profile = mkdtempSync(join(tmpdir(), "dom-traversal-chrome-"));
const launchArgs = ["--use-mock-keychain", "--password-store=basic"];
const child = spawn(
	chrome,
	["--headless=new", "--remote-debugging-port=0", "--no-first-run", "--no-default-browser-check", ...launchArgs, `--user-data-dir=${profile}`],
	{ stdio: ["ignore", "ignore", "pipe"] },
);
let complete = false;
try {
	let buffer = "";
	const port = await new Promise((done, reject) => {
		child.stderr.on("data", (chunk) => {
			buffer += chunk;
			const match = buffer.match(/ws:\/\/127\.0\.0\.1:(\d+)\//);
			if (match) done(Number(match[1]));
		});
		child.on("exit", (code) => reject(Error(`Chrome exited ${code}\n${buffer}`)));
		setTimeout(() => reject(Error(`Chrome start timed out\n${buffer}`)), 20000);
	});
	const version = await (await fetch(`http://127.0.0.1:${port}/json/version`)).json();
	const evaluateInNewTab = async () => {
		const tab = await (await fetch(`http://127.0.0.1:${port}/json/new?about:blank`, { method: "PUT" })).json();
		const socket = new WebSocket(tab.webSocketDebuggerUrl);
		let sequence = 0;
		const pending = new Map();
		socket.addEventListener("message", (event) => {
			const message = JSON.parse(event.data);
			if (message.id && pending.has(message.id)) {
				pending.get(message.id)(message);
				pending.delete(message.id);
			}
		});
		await new Promise((done) => socket.addEventListener("open", done));
		const call = (method, params = {}) =>
			new Promise((done, reject) => {
				const id = ++sequence;
				pending.set(id, (message) => (message.error ? reject(Error(JSON.stringify(message.error))) : done(message.result)));
				socket.send(JSON.stringify({ id, method, params }));
			});
		await call("Runtime.enable");
		const evaluated = await call("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
		socket.close();
		if (evaluated.exceptionDetails)
			throw Error(evaluated.exceptionDetails.exception?.description || evaluated.exceptionDetails.text);
		await fetch(`http://127.0.0.1:${port}/json/close/${tab.id}`, { method: "PUT" });
		return JSON.parse(evaluated.result.value);
	};
	const realmA = await evaluateInNewTab();
	const realmB = await evaluateInNewTab();
	if (realmA.realmsAgree !== true) throw Error(`probe's main/iframe realms disagree: ${realmA.realmsAgree}`);
	if (JSON.stringify(realmA) !== JSON.stringify(realmB)) throw Error("two top-level realms disagree");
	const control = {
		channel: "Stable",
		platform: "darwin-arm64",
		browser: version.Browser.replace("Chrome/", ""),
		v8: version["V8-Version"],
		product: version.Browser,
		userAgent: version["User-Agent"],
		headless: true,
		context: "about:blank (three realms agree)",
		launchArgs,
		executableSha256: sha(chrome),
		probe: "dom_traversal_probe.js",
		probeSha256: sha(probePath),
		collectedAt: new Date().toISOString(),
		collector: "dom-traversal-chrome-control.mjs (raw CDP Runtime.evaluate, fresh temporary profile, 3 realms)",
		errors: [],
		result: realmA,
	};
	writeFileSync(outPath, `${JSON.stringify(control, null, 2)}\n`);
	complete = true;
} finally {
	child.kill("SIGKILL");
	if (complete) rmSync(profile, { recursive: true, force: true });
	else console.error(`Capture failed; profile preserved at ${profile}`);
}
