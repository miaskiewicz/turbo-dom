// One process owns one real Node global. Original WPT var bindings cannot
// be restored in that global, so process exit is this host's teardown.
import { exit as processExit, stdout } from "node:process";
import { CLASSLIST_CHECK } from "./classlist-observer-proof.mjs";
import { MutationObserver as RuntimeMutationObserver } from "./npm-conformance-runtime.mjs";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { createHash } from "node:crypto";
import { createRequire } from "node:module";
import vm from "node:vm";
import { setTimeout as tick } from "node:timers/promises";
import { withOwnedGlobalWindow } from "../../src/runtime/owned-global-window.mjs";
import { createEnvironment } from "./npm-conformance-runtime.mjs";
import {
	setParserMode,
	getParser,
	parserAllowsOptionalNativeHost,
} from "../../src/runtime/parser.mjs";
import { CONFORMANCE_ENV } from "./conformance-mode.mjs";
const writeOutput = stdout.write.bind(stdout);
const [root, file, mode, parser] = process.argv.slice(2);
if (file !== "dom/nodes/Element-classlist.html")
	throw Error(
		"Process host is limited to the reviewed original classList file",
	);
if (!["chrome", "spec"].includes(mode) || !["native", "wasm"].includes(parser))
	throw Error("Explicit conformance and parser modes required");
process.env[CONFORMANCE_ENV] = mode;
const sha = (value) => createHash("sha256").update(value).digest("hex");
const helperSha256 = sha(readFileSync(new URL(import.meta.url)));
const require = createRequire(import.meta.url),
	expectedBinding = require(
		parser === "native" ? "../../index.js" : "../../pkg/turbo_dom_parser.js",
	);
const html = readFileSync(join(root, file), "utf8"),
	harness = readFileSync(join(root, "resources/testharness.js"), "utf8");
const scripts = [];
for (const [, attrs, inline] of html.matchAll(
	/<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi,
)) {
	const resource = /\bsrc=["']?([^\s"'>]+)/.exec(attrs)?.[1];
	if (resource) {
		if (
			![
				"/resources/testharness.js",
				"/resources/testharnessreport.js",
			].includes(resource)
		)
			throw Error("Unreviewed WPT resource");
	} else scripts.push(inline);
}
setParserMode(parser);
const body = html.replace(/<script\b[^>]*>[\s\S]*?<\/script\s*>/gi, "");
const { environment: env } = withOwnedGlobalWindow(() =>
	createEnvironment(body, { observable: false }),
);
if (
	env.window !== globalThis ||
	window !== globalThis ||
	Array !== [].constructor
)
	throw Error("Owned realm identity failed");
if (
	getParser() !== expectedBinding ||
	parserAllowsOptionalNativeHost() !== (parser === "native")
)
	throw Error("Genuine parser identity failed");
if (env.conformance.id !== (mode === "spec" ? "spec" : "chrome-158"))
	throw Error("Conformance mode identity failed");
if (
	globalThis.MutationObserver !== RuntimeMutationObserver ||
	!vm.runInThisContext(CLASSLIST_CHECK)
)
	throw Error("Canonical observer behavior proof failed");
vm.runInThisContext(harness, { filename: "testharness.js" });
setup({ explicit_done: true, output: false });
const results = [];
let complete = null;
add_result_callback((t) =>
	results.push({ name: t.name, status: t.status, message: t.message }),
);
add_completion_callback((_, status) => {
	complete = { status: status.status, message: status.message };
});
vm.runInThisContext(
	'test(()=>assert_unreached("window css assertion proof"),"__window_css_failure_proof");',
);
for (const source of scripts)
	vm.runInThisContext(source, { filename: file, timeout: 5000 });
dispatchEvent(new Event("load"));
done();
for (let i = 0; i < 50 && !complete; i++) await tick(0);
if (!complete) throw Error("WPT did not complete");
const output = JSON.stringify({
	results,
	complete,
	host: {
		profile: env.conformance.id,
		parser,
		mode,
		model: "engine-owned-node-global",
		observerProof: "canonical-runtime-takeRecords",
		teardown: "fresh-process-exit",
		windowIsNodeGlobal: env.window === globalThis,
		arrayIntrinsicIdentity: Array === [].constructor,
		genuineParser: true,
		helperSha256,
		sourceSha256: sha(html),
		executedScriptsSha256: sha(scripts.join("\0")),
		harnessSha256: sha(harness),
	},
});
await new Promise((resolve, reject) =>
	writeOutput(output, (error) => (error ? reject(error) : resolve())),
);
processExit(0);
