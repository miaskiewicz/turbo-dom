// Scriptless CSS delivery through one genuine owned Window per process.
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { basename } from "node:path";
import { withOwnedGlobalWindow } from "../../src/runtime/owned-global-window.mjs";
import { getParser, setParserMode } from "../../src/runtime/parser.mjs";
import { CONFORMANCE_ENV } from "./conformance-mode.mjs";
import { createEnvironment } from "./npm-conformance-runtime.mjs";

const [file, mode, parser, output] = process.argv.slice(2);
if (
	!file ||
	!output ||
	!["spec", "chrome"].includes(mode) ||
	!["native", "wasm"].includes(parser)
)
	throw Error("Pass source, explicit mode/parser and fresh output");
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const directory = new URL(
	"../../crates/turbo-dom-raster/tests/fixtures/wpt-intrinsic-clone/",
	import.meta.url,
);
const manifestBytes = readFileSync(new URL("manifest.json", directory));
const manifest = JSON.parse(manifestBytes);
const name = basename(file);
const entries = Object.entries(manifest.resources).filter(
	([, record]) => record.file === name,
);
if (entries.length !== 1) throw Error("One exact original resource required");
const [resourcePath, record] = entries[0];
const html = readFileSync(file, "utf8");
if (sha(html) !== record.sha256 || /<script\b/i.test(html))
	throw Error("Original source hash or scriptless contract failed");
process.env[CONFORMANCE_ENV] = mode;
setParserMode(parser);
const binding = createRequire(import.meta.url)(
	parser === "native" ? "../../index.js" : "../../pkg/turbo_dom_parser.js",
);
const { environment } = withOwnedGlobalWindow(() =>
	createEnvironment(html, { observable: false }),
);
if (
	getParser() !== binding ||
	environment.window !== globalThis ||
	environment.conformance.id !== (mode === "spec" ? "spec" : "chrome-158") ||
	document.contentType !== "text/html" ||
	document.doctype?.name !== "html" ||
	document.compatMode !== "CSS1Compat"
)
	throw Error(
		"Actual parser/owned Window/profile/HTML document identity failed",
	);
const snapshot = `<!doctype html>${document.documentElement.outerHTML}`;
writeFileSync(output, snapshot, { flag: "wx" });
writeFileSync(
	`${output}.json`,
	`${JSON.stringify(
		{
			name,
			resourcePath,
			sourceSha256: sha(html),
			snapshotSha256: sha(readFileSync(output)),
			manifestSha256: sha(manifestBytes),
			hostSha256: sha(readFileSync(new URL(import.meta.url))),
			parser,
			mode,
			genuineParser: true,
			ownedRealm: true,
			mime: document.contentType,
			compatMode: document.compatMode,
			doctype: document.doctype.name,
			scope:
				"Scriptless original CSS reftest serialization only; no browser-layout or DOM-conformance claim",
		},
		null,
		2,
	)}\n`,
	{ flag: "wx" },
);
