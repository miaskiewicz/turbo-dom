// A fresh process owns each original WPT global and its var bindings.

import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import vm from "node:vm";
import { withOwnedGlobalWindow } from "../../src/runtime/owned-global-window.mjs";
import { getParser, setParserMode } from "../../src/runtime/parser.mjs";
import { CONFORMANCE_ENV } from "./conformance-mode.mjs";
import { createEnvironment } from "./npm-conformance-runtime.mjs";

const [file, mode, parser, output] = process.argv.slice(2);
if (!["spec", "chrome"].includes(mode) || !["native", "wasm"].includes(parser))
	throw Error("Explicit conformance/parser modes required");
if (!/transform-containing-block-dynamic-1[ab]\.html$/.test(file))
	throw Error("Only the reviewed original WPT files are allowed");
const sha = (value) => createHash("sha256").update(value).digest("hex");
const html = readFileSync(file, "utf8");
const oracle = JSON.parse(
	readFileSync(
		new URL(
			"../../crates/turbo-dom-raster/tests/fixtures/fixed-static-origin-chrome158-v3.json",
			import.meta.url,
		),
	),
);
const control = oracle.wpt.find((row) => file.endsWith(row.name));
if (!control || control.sha256 !== sha(html))
	throw Error("WPT source hash differs");
process.env[CONFORMANCE_ENV] = mode;
setParserMode(parser);
const require = createRequire(import.meta.url);
const binding = require(
	parser === "native" ? "../../index.js" : "../../pkg/turbo_dom_parser.js",
);
const { environment } = withOwnedGlobalWindow(() =>
	createEnvironment(html, { observable: false }),
);
if (
	getParser() !== binding ||
	environment.window !== globalThis ||
	environment.conformance.id !== (mode === "spec" ? "spec" : "chrome-158")
)
	throw Error("Parser/realm/conformance identity failed");
const scripts = [...html.matchAll(/<script>([\s\S]*?)<\/script>/g)].map(
	(match) => match[1],
);
if (scripts.length !== 1) throw Error("Unexpected original script count");
vm.runInThisContext(scripts[0], { filename: file, timeout: 5000 });
if (document.doctype?.name !== "html")
	throw Error("Original standards doctype lost");
writeFileSync(output, `<!doctype html>${document.documentElement.outerHTML}`, {
	flag: "wx",
});
writeFileSync(
	`${output}.json`,
	`${JSON.stringify({ file, sourceSha256: sha(html), scriptSha256: sha(scripts[0]), mode, parser, genuineParser: true, ownedRealm: true, outputSha256: sha(readFileSync(output)), teardown: "fresh-process-exit" }, null, 2)}\n`,
	{ flag: "wx" },
);
