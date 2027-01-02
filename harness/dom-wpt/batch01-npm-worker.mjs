// Batch-01 npm lane worker.
//
// stdin payload:
//   {
//     "fixtureSource": "<HTML bytes as UTF-8 string>",
//     "fixturePath":   "dom/nodes/...html",
//     "inlineScripts": [{"name":"...","source":"..."}, ...],
//     "harness":       "<testharness.js source>",
//     "report":        "<testharnessreport.js source>"
//   }
//
// Runs the harness + fixture in a vm.Context whose globals come from
// createEnvironment(). Captures subtest rows via the testharness callbacks.
// Emits one JSON object to stdout with the raw per-subtest rows, the
// completion record, the resolved parser inventory and the conformance
// mode. No row is relabelled; a real FAIL stays FAIL, a real timeout stays
// timeout. Only the top-level wrapper categorises the overall outcome.
import { createEnvironment } from "../../src/runtime/index.mjs";
import {
	getParser,
	getParserSelection,
} from "../../src/runtime/parser.mjs";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const stdin = readFileSync(0, "utf8");
const payload = JSON.parse(stdin);

const parserMode = process.env.TURBO_DOM_PARSER || "auto";
const conformance = process.env.TURBO_DOM_WPT_CONFORMANCE || "chrome";

let parserKindObserved = "unknown";
try {
	getParser();
	parserKindObserved = getParserSelection().mode || "unknown";
} catch (error) {
	process.stdout.write(
		JSON.stringify({
			outcome: "harness-error",
			reason: `parser-load: ${error.message}`,
			parserMode,
			conformance,
			results: [],
			complete: null,
		}),
	);
	process.exit(0);
}

let env;
try {
	env = createEnvironment(payload.fixtureSource, {
		domConformance: conformance,
	});
} catch (error) {
	process.stdout.write(
		JSON.stringify({
			outcome: "harness-error",
			reason: `createEnvironment: ${error.message}`,
			parserMode,
			conformance,
			parserKind: parserKindObserved,
			results: [],
			complete: null,
		}),
	);
	process.exit(0);
}

const sandbox = {};
for (const key of env.globalKeys || []) {
	if (typeof key !== "string") continue;
	try {
		sandbox[key] = env.window[key];
	} catch {
		// unobservable or lazy; skip
	}
}
const context = vm.createContext(sandbox);
context.self = context;
context.window = context;
context.parent = context;
context.top = context;
context.globalThis = context;
context.console = console;
context.setTimeout = setTimeout;
context.clearTimeout = clearTimeout;
context.setInterval = setInterval;
context.clearInterval = clearInterval;
context.queueMicrotask = queueMicrotask;
context.Promise = Promise;

const results = [];
let complete = null;
let finish;
const done = new Promise((resolve) => {
	finish = resolve;
});

// WPT `<meta name=timeout content=long>` is 60 s per upstream convention;
// the Batch-1 NodeList micro-benchmark variants assume a native collection
// proxy (1e5 iterations of `nodeList[j]`). The npm runtime routes those
// through a Proxy so a correct implementation reads authentically slower.
// Use the WPT "long" cap here: a script that cannot finish in 60 s is a
// genuine hang and gets the honest `timeout` outcome.
const INLINE_TIMEOUT_MS = 60000;
function runScript(source, filename, timeout) {
	return vm.runInContext(source, context, {
		filename,
		timeout: timeout ?? INLINE_TIMEOUT_MS,
	});
}

function emit(extra) {
	process.stdout.write(
		JSON.stringify({
			parserMode,
			parserKind: parserKindObserved,
			conformance,
			results,
			complete,
			...extra,
		}),
	);
	process.exit(0);
}

try {
	runScript(payload.harness, "resources/testharness.js", 10000);
} catch (error) {
	emit({
		outcome: "harness-error",
		reason: `testharness.js: ${error?.message || String(error)}`,
	});
}
try {
	runScript(payload.report, "resources/testharnessreport.js", 10000);
} catch (error) {
	emit({
		outcome: "harness-error",
		reason: `testharnessreport.js: ${error?.message || String(error)}`,
	});
}

try {
	// Silence testharness body output; capture rows via the callbacks instead.
	runScript("setup({output:false});", "batch01-setup.js", 2000);
	runScript(
		"add_result_callback(t=>__batch01__.rows.push({name:t.name,status:t.status,message:t.message,stack:t.stack}));" +
			"add_completion_callback((tests,status)=>__batch01__.complete={status:status.status,message:status.message});",
		"batch01-callbacks.js",
		2000,
	);
} catch (error) {
	emit({
		outcome: "harness-error",
		reason: `setup/callback: ${error?.message || String(error)}`,
	});
}
context.__batch01__ = { rows: results, complete: null };
Object.defineProperty(context, "__batch01__", {
	value: context.__batch01__,
	configurable: false,
	writable: false,
});

let scriptTimedOut = false;
for (const { name, source } of payload.inlineScripts) {
	try {
		runScript(source, name);
	} catch (error) {
		const code = error && error.code;
		if (code === "ERR_SCRIPT_EXECUTION_TIMEOUT") {
			scriptTimedOut = true;
			results.push({
				name: `__inline_script_timeout__:${name}`,
				status: 2,
				message: `inline script exceeded ${INLINE_TIMEOUT_MS}ms`,
			});
			break;
		}
		// Script error becomes a harness row by testharness convention; preserve
		// the raw outcome instead of relabeling.
		results.push({
			name: `__inline_script_error__:${name}`,
			status: 3,
			message: `${error?.name || "Error"}: ${error?.message || String(error)}`,
			stack: error?.stack || null,
		});
	}
}

// testharness.js finishes synchronous `test()` cases once the load event fires.
try {
	env.window.dispatchEvent(new env.window.Event("load"));
} catch (error) {
	emit({
		outcome: "harness-error",
		reason: `load-dispatch: ${error?.message || String(error)}`,
	});
}

// Record any completion that fires synchronously.
if (context.__batch01__.complete) complete = context.__batch01__.complete;

// Poll for async completion (bounded) — mirror selection-range runner.
const deadline = Date.now() + 10000;
(async () => {
	while (Date.now() < deadline && !context.__batch01__.complete) {
		await new Promise((resolve) => setTimeout(resolve, 10));
	}
	finish();
})();

await Promise.race([
	done,
	new Promise((resolve) => setTimeout(resolve, 10500)),
]);

complete = context.__batch01__.complete;
if (scriptTimedOut) {
	emit({
		outcome: "timeout",
		reason: `inline script exceeded ${INLINE_TIMEOUT_MS}ms`,
	});
}
if (complete === null) {
	emit({
		outcome: "timeout",
		reason: "harness did not complete within 10s",
	});
}
emit({ outcome: "complete" });
