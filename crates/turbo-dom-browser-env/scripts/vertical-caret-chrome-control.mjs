// Capture committed vertical keyboard caret-navigation + rendered-line Home/End steps in an
// independently installed headless Chrome (turbo-dom#610, extending #604's
// editing-selection-chrome-control.mjs). Each step either evaluates script or drives a real
// caret-movement key through CDP (Input.dispatchKeyEvent for ArrowUp/ArrowDown/ArrowLeft/
// ArrowRight/Home/End, with the Shift modifier for selection extension; a `canceled` key step is
// dispatched but a page keydown listener calls preventDefault so Chrome applies no default).
//
// In addition to the per-step selection snapshot, the collector records, per focused control and
// value, the caret-line GEOMETRY Chrome lays out: a flat [x, top, bottom] triple for every value
// offset 0..=value.length, measured in-page with a style-matched mirror (a `<div>` copying the
// control's font / width / wrapping, offsets read from Range client rects). The binding host test
// replays that geometry through a stub `__tsNs.registerControlCaretGeometry` seam, so the binding
// resolves the SAME rendered lines Chrome did and its selection results must match this control.
//
// Self-contained CDP over --remote-debugging-pipe, matching editing-selection-chrome-control.mjs.
import { createHash } from "node:crypto";
import { spawn } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const { values } = parseArgs({
	options: {
		steps: { type: "string" },
		out: { type: "string" },
		chrome: { type: "string" },
	},
});
if (!values.steps || !values.chrome)
	throw Error(
		"Pass --chrome /path/to/chrome --steps committed-steps.json [--out control.json]",
	);
const hash = (path) =>
	createHash("sha256").update(readFileSync(path)).digest("hex");
const probe = resolve(values.steps),
	collector = fileURLToPath(import.meta.url);
const profile = mkdtempSync(join(tmpdir(), "vertical-caret-chrome-"));
const server = createServer((_request, response) => {
	response.setHeader("Content-Type", "text/html");
	response.end("<!doctype html><html><head></head><body></body></html>");
});
await new Promise((done) => server.listen(0, "127.0.0.1", done));
const flags = [
	"--headless=new",
	"--use-mock-keychain",
	"--password-store=basic",
	"--remote-debugging-pipe",
	`--user-data-dir=${profile}`,
	"--no-first-run",
	"--no-default-browser-check",
	"--disable-extensions",
	"--disable-component-extensions-with-background-pages",
	"--force-device-scale-factor=1",
	"about:blank",
];
const chrome = spawn(resolve(values.chrome), flags, {
	stdio: ["ignore", "ignore", "ignore", "pipe", "pipe"],
});
const [, , , input, output] = chrome.stdio;
let buffer = "",
	sequence = 0;
const pending = new Map();
output.on("data", (chunk) => {
	buffer += chunk;
	let end;
	while ((end = buffer.indexOf("\0")) >= 0) {
		const message = JSON.parse(buffer.slice(0, end));
		buffer = buffer.slice(end + 1);
		const waiter = message.id && pending.get(message.id);
		if (!waiter) continue;
		pending.delete(message.id);
		if (message.error) waiter.reject(Error(JSON.stringify(message.error)));
		else waiter.resolve(message.result);
	}
});
const call = (method, params = {}, sessionId) =>
	new Promise((resolveCall, reject) => {
		const id = ++sequence;
		pending.set(id, { resolve: resolveCall, reject });
		input.write(`${JSON.stringify({ id, method, params, sessionId })}\0`);
	});

// In-page geometry capture: the style-matched mirror. Installed once by the setup step as
// window.capture(); each call snapshots the current window.c control+value into window.__geom,
// keyed by `id\u0001value`, idempotently.
const CAPTURE = `window.__geom = window.__geom || {};
window.capture = () => {
  const c = window.c; if (!c) return;
  const value = c.value, key = c.id + '\\u0001' + value;
  if (Object.prototype.hasOwnProperty.call(window.__geom, key)) return;
  const cs = getComputedStyle(c);
  const mirror = document.createElement('div');
  for (const p of ['fontFamily','fontSize','fontWeight','fontStyle','fontVariant','letterSpacing','wordSpacing','lineHeight','textTransform','textIndent','tabSize'])
    mirror.style[p] = cs[p];
  mirror.style.position = 'absolute'; mirror.style.visibility = 'hidden';
  mirror.style.top = '0'; mirror.style.left = '0';
  mirror.style.margin = '0'; mirror.style.border = '0'; mirror.style.padding = '0';
  mirror.style.whiteSpace = 'pre-wrap'; mirror.style.overflowWrap = 'break-word'; mirror.style.wordBreak = 'normal';
  const padL = parseFloat(cs.paddingLeft) || 0, padR = parseFloat(cs.paddingRight) || 0;
  mirror.style.width = (c.clientWidth - padL - padR) + 'px';
  const text = document.createTextNode(value);
  mirror.appendChild(text);
  document.body.appendChild(mirror);
  const base = mirror.getBoundingClientRect(), range = document.createRange();
  const boxes = [];
  const len = value.length;
  for (let i = 0; i <= len; i++) {
    let x, top, bottom;
    if (len === 0) { range.setStart(text, 0); range.setEnd(text, 0); const r = range.getBoundingClientRect(); x = r.left; top = r.top; bottom = r.bottom; }
    else if (i < len) { range.setStart(text, i); range.setEnd(text, i + 1); const r = range.getBoundingClientRect(); x = r.left; top = r.top; bottom = r.bottom; }
    else { range.setStart(text, i - 1); range.setEnd(text, i); const r = range.getBoundingClientRect(); x = r.right; top = r.top; bottom = r.bottom; }
    boxes.push(x - base.left, top - base.top, bottom - base.top);
  }
  document.body.removeChild(mirror);
  window.__geom[key] = boxes;
};
'captured';`;

try {
	const version = await call("Browser.getVersion");
	const { targetId } = await call("Target.createTarget", {
		url: `http://127.0.0.1:${server.address().port}/`,
	});
	const { sessionId } = await call("Target.attachToTarget", {
		targetId,
		flatten: true,
	});
	await call("Runtime.enable", {}, sessionId);
	for (let attempt = 0; attempt < 100; attempt++) {
		const ready = await call(
			"Runtime.evaluate",
			{ expression: "document.readyState", returnByValue: true },
			sessionId,
		);
		if (ready.result.value === "complete") break;
		await new Promise((done) => setTimeout(done, 20));
	}
	const evaluate = async (expression) => {
		const value = await call(
			"Runtime.evaluate",
			{ expression, awaitPromise: true, returnByValue: true },
			sessionId,
		);
		if (value.exceptionDetails)
			throw Error(JSON.stringify(value.exceptionDetails));
		return value.result.value;
	};
	// Caret-movement keys: code / Windows virtual key code (Blink's editing key bindings).
	const keys = {
		ArrowLeft: { code: "ArrowLeft", windowsVirtualKeyCode: 37 },
		ArrowUp: { code: "ArrowUp", windowsVirtualKeyCode: 38 },
		ArrowRight: { code: "ArrowRight", windowsVirtualKeyCode: 39 },
		ArrowDown: { code: "ArrowDown", windowsVirtualKeyCode: 40 },
		Home: { code: "Home", windowsVirtualKeyCode: 36 },
		End: { code: "End", windowsVirtualKeyCode: 35 },
	};
	const SHIFT = 8; // CDP modifier bit for Shift.
	const results = [];
	await evaluate(CAPTURE);
	for (const step of JSON.parse(readFileSync(probe, "utf8"))) {
		if (step.eval !== undefined) {
			results.push(await evaluate(step.eval));
			// A step may have switched window.c or changed its value: snapshot its geometry.
			await evaluate("window.capture && window.capture()");
		} else {
			const spec = keys[step.key];
			if (!spec) throw Error(`unknown key step ${JSON.stringify(step)}`);
			const modifiers = step.shift ? SHIFT : 0;
			for (const type of ["rawKeyDown", "keyUp"])
				await call(
					"Input.dispatchKeyEvent",
					{
						type,
						key: step.key,
						...spec,
						nativeVirtualKeyCode: spec.windowsVirtualKeyCode,
						modifiers,
					},
					sessionId,
				);
		}
		// Text-control selectionchange / select are queued tasks: let every step's events flush
		// before the next take() reads them (a generous settle so an async `select` task never
		// lands in the next step's window, matching the binding's synchronous post-step drain).
		await new Promise((done) => setTimeout(done, 250));
	}
	const geometry = await evaluate("JSON.stringify(window.__geom)");
	const control = {
		browser: version.product,
		v8: version.jsVersion,
		steps: probe.split("/").pop(),
		stepsSha256: hash(probe),
		collectorSha256: hash(collector),
		flags: flags.map((flag) =>
			flag.startsWith("--user-data-dir=")
				? "--user-data-dir=<fresh-profile>"
				: flag,
		),
		geometry: JSON.parse(geometry),
		result: results,
	};
	const text = `${JSON.stringify(control, null, 2)}\n`;
	if (values.out) writeFileSync(resolve(values.out), text);
	else process.stdout.write(text);
	await call("Browser.close").catch(() => {});
} finally {
	const exited =
		chrome.exitCode === null && chrome.signalCode === null
			? new Promise((done) => chrome.once("exit", done))
			: null;
	chrome.kill();
	await exited;
	await new Promise((done) => server.close(done));
	rmSync(profile, { recursive: true, force: true, maxRetries: 10 });
}
