// Each file gets an actual Node realm and a genuine same-origin blank-frame host.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import vm from "node:vm";
import { setTimeout as tick } from "node:timers/promises";
import { createEnvironment } from "./npm-conformance-runtime.mjs";
import { installBlankFrameHost } from "./npm-blank-frame-host.mjs";
import { bindDocumentRealmTypeError } from "../../src/runtime/dom.mjs";
import {
	setParserMode,
	parserAllowsOptionalNativeHost,
} from "../../src/runtime/parser.mjs";
const [root, file, mode, parser] = process.argv.slice(2);
setParserMode(parser);
const realTimeout = globalThis.setTimeout,
	realClear = globalThis.clearTimeout,
	timers = new Set();
const html = readFileSync(join(root, file), "utf8"),
	scripts = [];
for (const [, attrs, inline] of html.matchAll(
	/<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi,
)) {
	const source = /\bsrc=["']([^"']+)["']/.exec(attrs)?.[1];
	if (source) {
		if (
			![
				"/resources/testharness.js",
				"/resources/testharnessreport.js",
			].includes(source)
		)
			throw Error("Unreviewed resource");
	} else scripts.push(inline);
}
const body = html.replace(/<script\b[^>]*>[\s\S]*?<\/script\s*>/gi, ""),
	env = createEnvironment(body, { observable: true }),
	host = globalThis;
if (parserAllowsOptionalNativeHost() !== (parser === "native"))
	throw Error("Parser adapter selection failed");
bindDocumentRealmTypeError(env.document, TypeError);
const intrinsics = new Set([
	"globalThis",
	"Object",
	"Array",
	"Function",
	"Promise",
	"Symbol",
	"TypeError",
	"Error",
	"RangeError",
	"SyntaxError",
	"ReferenceError",
	"EvalError",
	"URIError",
	"AggregateError",
	"Reflect",
]);
for (const key of env.globalKeys)
	if (typeof key === "string" && !intrinsics.has(key))
		Object.defineProperty(host, key, {
			configurable: true,
			writable: true,
			value: env.window[key],
		});
host.window = host.self = host.parent = host.top = env.window;
host.setTimeout = env.window.setTimeout = (fn, delay, ...args) => {
	const id = realTimeout(fn, delay, ...args);
	timers.add(id);
	return id;
};
host.clearTimeout = env.window.clearTimeout = (id) => {
	timers.delete(id);
	realClear(id);
};
const frames = installBlankFrameHost(env, env.window);
try {
	const frame = env.document.createElement("iframe");
	frame.name = "__frameHostProof";
	env.document.body.append(frame);
	const child = frame.contentWindow;
	const genuine =
		child !== null &&
		child.document !== env.document &&
		child.document.defaultView === child &&
		env.window.__frameHostProof === child;
	frame.remove();
	frames.scan();
	if (!genuine) throw Error("Frame adapter did not create a real child realm");
	vm.runInThisContext(
		readFileSync(join(root, "resources/testharness.js"), "utf8"),
		{ filename: "testharness.js" },
	);
	for (const key of Reflect.ownKeys(env.window))
		if (!(key in host)) host[key] = env.window[key];
	host.setup({ explicit_done: true, output: false });
	const results = [];
	let complete = null;
	host.add_result_callback((t) =>
		results.push({ name: t.name, status: t.status, message: t.message }),
	);
	host.add_completion_callback((_, s) => {
		complete = { status: s.status, message: s.message };
	});
	vm.runInThisContext(
		'test(()=>assert_unreached("window css assertion proof"),"__window_css_failure_proof");',
	);
	for (const source of scripts)
		vm.runInThisContext(source, { filename: file, timeout: 5000 });
	host.done();
	env.window.dispatchEvent(new env.window.Event("load"));
	await frames.waitForLoads();
	for (let attempt = 0; attempt < 50 && !complete; attempt++) await tick(0);
	if (!complete) throw Error("WPT did not complete");
	process.stdout.write(
		JSON.stringify({
			results,
			complete,
			host: {
				profile: env.conformance.id,
				parser,
				nativeParser: parserAllowsOptionalNativeHost(),
				mode,
				frameModel: frames.model,
				genuineChildRealm: genuine,
				windowIsNodeGlobal: false,
			},
		}),
	);
} finally {
	frames.dispose();
	env.reset();
	for (const id of timers) realClear(id);
}
