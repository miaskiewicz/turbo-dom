// Capture the committed platform-globals probe (src/platform_globals_probe.js) in an independently
// installed Chrome over raw CDP, and write src/platform_globals_chrome158.json (URL,
// URLSearchParams, TextEncoder, TextDecoder; miaskiewicz/turbo-dom gap/platform-globals).
// Self-contained: launches Chrome by --chrome path with a fresh temporary profile and no
// experimental flags, attaches CDP and evaluates the probe in an about:blank document
// (isSecureContext false), matching the binding's default document. Node 22+ required.
//
//   node platform-globals-chrome-control.mjs --chrome "/path/to/Google Chrome" \
//     --probe ../src/platform_globals_probe.js --out ../src/platform_globals_chrome158.json
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { parseArgs } from "node:util";

const { values } = parseArgs({
	options: {
		chrome: { type: "string" },
		probe: {
			type: "string",
			default: "crates/turbo-dom-browser-env/src/text_decoder_659_probe.js",
		},
		out: { type: "string" },
	},
});
if (!values.chrome || !values.probe || !values.out)
	throw Error(
		"Pass --chrome <path> --probe platform_globals_probe.js --out platform_globals_chrome158.json",
	);
const chrome = resolve(values.chrome),
	probePath = resolve(values.probe),
	outPath = resolve(values.out);
const sha = (path) =>
	createHash("sha256").update(readFileSync(path)).digest("hex");
const profile = mkdtempSync(join(tmpdir(), "platform-globals-chrome-"));
const launchArgs = ["--use-mock-keychain", "--password-store=basic"];
const child = spawn(
	chrome,
	[
		"--headless=new",
		"--remote-debugging-port=0",
		"--no-first-run",
		"--no-default-browser-check",
		...launchArgs,
		`--user-data-dir=${profile}`,
	],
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
		child.on("exit", (code) =>
			reject(Error(`Chrome exited ${code}\n${buffer}`)),
		);
		setTimeout(() => reject(Error(`Chrome start timed out\n${buffer}`)), 20000);
	});
	const version = await (
		await fetch(`http://127.0.0.1:${port}/json/version`)
	).json();
	const tab = await (
		await fetch(`http://127.0.0.1:${port}/json/new?about:blank`, {
			method: "PUT",
		})
	).json();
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
			pending.set(id, (message) =>
				message.error
					? reject(Error(JSON.stringify(message.error)))
					: done(message.result),
			);
			socket.send(JSON.stringify({ id, method, params }));
		});
	await call("Runtime.enable");
	const evaluated = await call("Runtime.evaluate", {
		expression: readFileSync(probePath, "utf8"),
		returnByValue: true,
		awaitPromise: true,
	});
	if (evaluated.exceptionDetails)
		throw Error(
			evaluated.exceptionDetails.exception?.description ||
				evaluated.exceptionDetails.text,
		);
	const control = {
		channel: "Stable",
		platform: "darwin-arm64",
		browser: version.Browser.replace("Chrome/", ""),
		v8: version["V8-Version"],
		product: version.Browser,
		userAgent: version["User-Agent"],
		headless: true,
		context: "about:blank (isSecureContext false)",
		launchArgs,
		executableSha256: sha(chrome),
		probe: "text_decoder_659_probe.js",
		probeSha256: sha(probePath),
		collectedAt: new Date().toISOString(),
		collector:
			"text-decoder-659-chrome-control.mjs (raw CDP Runtime.evaluate, fresh temporary profile)",
		errors: [],
		result: JSON.parse(evaluated.result.value),
	};
	writeFileSync(outPath, `${JSON.stringify(control, null, 2)}\n`);
	socket.close();
	complete = true;
} finally {
	child.kill("SIGKILL");
	if (complete) rmSync(profile, { recursive: true, force: true });
	else console.error(`Capture failed; profile preserved at ${profile}`);
}
