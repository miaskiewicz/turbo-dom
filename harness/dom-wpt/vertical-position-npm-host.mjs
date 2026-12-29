// Fresh npm realm. Original static WPT markup, no geometry shims.
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { basename } from "node:path";
import { withOwnedGlobalWindow } from "../../src/runtime/owned-global-window.mjs";
import { getParser, setParserMode } from "../../src/runtime/parser.mjs";
import { CONFORMANCE_ENV } from "./conformance-mode.mjs";
import { createEnvironment } from "./npm-conformance-runtime.mjs";

const [file, mode, parser, output] = process.argv.slice(2);
if (!["spec", "chrome"].includes(mode) || !["native", "wasm"].includes(parser))
	throw Error("Explicit conformance/parser modes required");
const sha = (value) => createHash("sha256").update(value).digest("hex");
const directory = new URL(
	"../../crates/turbo-dom-raster/tests/fixtures/wpt-vertical-position/",
	import.meta.url,
);
const manifest = JSON.parse(readFileSync(new URL("manifest.json", directory)));
const name = basename(file);
const record = manifest.resources[`css/css-writing-modes/${name}`];
const html = readFileSync(file, "utf8");
if (!record || sha(html) !== record.sha256 || /<script\b/i.test(html))
	throw Error("Unreviewed or nonstatic WPT input");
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
	environment.conformance.id !== (mode === "spec" ? "spec" : "chrome-158") ||
	document.doctype?.name !== "html"
)
	throw Error("Parser/realm/mode/doctype identity failed");
writeFileSync(output, `<!doctype html>${document.documentElement.outerHTML}`, {
	flag: "wx",
});
writeFileSync(
	`${output}.json`,
	`${JSON.stringify({ name, sourceSha256: sha(html), snapshotSha256: sha(readFileSync(output)), parser, mode, genuineParser: true, ownedRealm: true, doctype: document.doctype.name }, null, 2)}\n`,
	{ flag: "wx" },
);
