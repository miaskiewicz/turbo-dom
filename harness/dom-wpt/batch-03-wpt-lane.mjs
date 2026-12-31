// Single-lane WPT runner for batch 3. Forked by `batch-03-wpt-runner.mjs`
// once per (parserMode, conformance, url) tuple, so TURBO_DOM_PARSER is
// honoured in isolation (a WASM lane never silently links the native addon).
//
// Usage: node batch-03-wpt-lane.mjs --url /dom/nodes/moveBefore/<file>.html
//                                   --conformance (spec|chrome-158)
//                                   --out /abs/path/to/lane.json
// TURBO_DOM_PARSER=(native|wasm) is required in the environment.
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { parseArgs } from "node:util";
import vm from "node:vm";

const here = dirname(fileURLToPath(import.meta.url));
const repo = resolve(here, "../..");
const { values } = parseArgs({
	options: {
		url: { type: "string" },
		conformance: { type: "string" },
		out: { type: "string" },
	},
});
if (!values.url || !values.conformance || !values.out) {
	throw new Error("--url, --conformance and --out are required");
}
const parserMode = process.env.TURBO_DOM_PARSER;
if (parserMode !== "native" && parserMode !== "wasm") {
	throw new Error(
		"TURBO_DOM_PARSER must be explicitly 'native' or 'wasm' in the environment",
	);
}
if (values.conformance !== "spec" && values.conformance !== "chrome-158") {
	throw new Error("--conformance must be 'spec' or 'chrome-158'");
}

const wptRoot = resolve(repo, "harness/dom-wpt/wpt-resources");
const htmlPath = `${wptRoot}${values.url}`;
const html = readFileSync(htmlPath, "utf8");
const harnessJs = readFileSync(`${wptRoot}/resources/testharness.js`, "utf8");
const harnessReportJs = readFileSync(
	`${wptRoot}/resources/testharnessreport.js`,
	"utf8",
);

const inlineScripts = [
	...html.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi),
]
	.filter((m) => !/\bsrc\s*=/i.test(m[1]))
	.map((m) => m[2]);
const bodyWithoutScripts = html.replace(
	/<script\b[^>]*>[\s\S]*?<\/script\s*>/gi,
	"",
);

const runtimeUrl = pathToFileURL(`${repo}/src/runtime/index.mjs`);
const runtime = await import(runtimeUrl);
const createEnvironment = runtime.createEnvironment;
const domConformance = values.conformance === "spec" ? "spec" : "chrome";
const envOptions = { domConformance };
if (values.conformance === "chrome-158") envOptions.chromeVersion = 158;
const env = createEnvironment(
	`<!doctype html><html><body>${bodyWithoutScripts}</body></html>`,
	envOptions,
);
const win = env.window;

const sandbox = {};
const context = vm.createContext(sandbox);
// Materialise lazy Window globals so they appear in Reflect.ownKeys.
const lazyGlobals = [
	"customElements",
	"history",
	"matchMedia",
	"performance",
	"navigator",
	"screen",
	"location",
	"document",
	"CustomElementRegistry",
	"CSS",
	"ResizeObserver",
	"IntersectionObserver",
	"MutationObserver",
	"queueMicrotask",
	"structuredClone",
	"fetch",
	"MessageChannel",
	"MessagePort",
];
for (const name of lazyGlobals) {
	try {
		void win[name];
	} catch {}
}
for (const key of Reflect.ownKeys(win)) {
	if (typeof key === "string" && key in sandbox) continue;
	try {
		sandbox[key] = win[key];
	} catch {}
}
sandbox.window = sandbox;
sandbox.self = sandbox;
sandbox.parent = sandbox;
sandbox.top = sandbox;
sandbox.console = console;
sandbox.setTimeout = (fn, ms, ...args) =>
	win.setTimeout(() => fn(...args), ms || 0);
sandbox.clearTimeout = (id) => win.clearTimeout(id);
sandbox.setInterval = (fn, ms, ...args) =>
	win.setInterval(() => fn(...args), ms || 0);
sandbox.clearInterval = (id) => win.clearInterval(id);

// Setter traps for testharness's add_result_callback / add_completion_callback:
// capture the real function, re-install it as a plain property, and
// queueMicrotask our wrapper so it runs against the fully-formed closure
// `tests` object before any inline synchronous `test()` call executes.
const subtests = [];
let overall = null;
const resultHandler = (t) => {
	subtests.push({
		name: t.name,
		status: t.status,
		message: t.message == null ? null : String(t.message),
		stack: t.stack == null ? null : String(t.stack),
	});
};
const completionHandler = (_tests, status) => {
	overall = {
		status: status.status,
		message: status.message == null ? null : String(status.message),
	};
};
const trap = (name, handler) => {
	let real = null;
	Object.defineProperty(sandbox, name, {
		configurable: true,
		get() {
			return real;
		},
		set(v) {
			real = v;
			Object.defineProperty(sandbox, name, {
				value: v,
				writable: true,
				configurable: true,
			});
			queueMicrotask(() => {
				try {
					v(handler);
				} catch {}
			});
		},
	});
};
trap("add_result_callback", resultHandler);
trap("add_completion_callback", completionHandler);

const consoleErrors = [];
const startedAt = Date.now();
let runError = null;
try {
	vm.runInContext(harnessJs, context, { filename: "testharness.js" });
	vm.runInContext(harnessReportJs, context, {
		filename: "testharnessreport.js",
	});
	// Drain microtasks so the callback registrations run against the harness's
	// fully-formed internal `tests` object BEFORE the inline tests fire.
	await Promise.resolve();
	await Promise.resolve();
	// HTML "named items" (window.<id>, window.<name> on img/form/embed/object)
	// are exposed by turbo-dom's Window proxy but NOT by a plain vm sandbox's
	// free-variable lookups. Install a dynamic getter so lookups resolve live
	// to `win[key]` and reflect moveBefore / insertBefore / removal (the
	// moveBefore-*-map tests move an id-mapped element into a shadow root and
	// then expect `window.<id>` to become undefined).
	const doc = win.document;
	const named = new Set();
	for (const el of doc.getElementsByTagName("*")) {
		const id = el.getAttribute("id");
		if (id) named.add(id);
		const nm = el.getAttribute("name");
		if (nm) named.add(nm);
	}
	for (const key of named) {
		if (typeof key === "string" && !(key in sandbox)) {
			Object.defineProperty(sandbox, key, {
				configurable: true,
				enumerable: true,
				get() {
					try { return win[key]; } catch { return undefined; }
				},
				set(v) {
					Object.defineProperty(sandbox, key, { value: v, writable: true, configurable: true, enumerable: true });
				},
			});
		}
	}
	for (const [i, script] of inlineScripts.entries()) {
		vm.runInContext(script, context, { filename: `inline-${i}.js` });
	}
	win.dispatchEvent(new win.Event("load"));
	for (let i = 0; i < 40; i++) {
		await new Promise((r) => setTimeout(r, 1));
	}
} catch (e) {
	runError = String(e.stack || e.message || e);
	consoleErrors.push(runError);
}

if (overall === null) {
	const summaryText = win.document.body.textContent || "";
	if (/Found \d+ tests?/.test(summaryText)) {
		overall = {
			status: 0,
			message: `derived from testharness summary: ${summaryText.match(/Found[^\n]+/)?.[0] || ""}`,
		};
	} else if (runError) {
		overall = { status: 1, message: `run error: ${runError}` };
	} else {
		overall = {
			status: 2,
			message: "completion callback never fired and no summary rendered",
		};
	}
}

env.reset();
writeFileSync(
	resolve(values.out),
	`${JSON.stringify(
		{
			url: values.url,
			parserMode,
			conformance: values.conformance,
			parserBindingReport: parserMode,
			durationMs: Date.now() - startedAt,
			subtests,
			overall,
			runError,
			consoleErrors,
		},
		null,
		2,
	)}\n`,
);
