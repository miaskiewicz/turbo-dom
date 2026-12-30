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
	"../../crates/turbo-dom-raster/tests/fixtures/wpt-flex-basis/",
	import.meta.url,
);
const manifest = JSON.parse(readFileSync(new URL("manifest.json", directory)));
const name = basename(file);
const records = Object.entries(manifest.resources).filter(([path]) =>
	path.endsWith(`/${name}`),
);
if (records.length !== 1) throw Error("One exact pinned WPT resource required");
const [resourcePath, record] = records[0];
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
	createEnvironment(name.endsWith(".xht") ? "<!doctype html>" : html, {
		observable: false,
	}),
);
if (
	getParser() !== binding ||
	environment.window !== globalThis ||
	environment.conformance.id !== (mode === "spec" ? "spec" : "chrome-158") ||
	document.doctype?.name !== "html"
)
	throw Error("Parser/realm/mode/doctype identity failed");
const mime = name.endsWith(".xht") ? "application/xhtml+xml" : "text/html";
const typedDocument =
	mime === "text/html" ? document : new DOMParser().parseFromString(html, mime);
if (
	typedDocument.contentType !== mime ||
	typedDocument.compatMode !== "CSS1Compat"
)
	throw Error("Actual typed document MIME/compatibility failed");
if (
	mime !== "text/html" &&
	(typedDocument.doctype.publicId !== "-//W3C//DTD XHTML 1.0 Strict//EN" ||
		typedDocument.doctype.systemId !==
			"http://www.w3.org/TR/xhtml1/DTD/xhtml1-strict.dtd" ||
		typedDocument.documentElement.namespaceURI !==
			"http://www.w3.org/1999/xhtml" ||
		!Array.from(typedDocument.querySelector("style").childNodes).some(
			(node) => node.nodeType === 4,
		))
)
	throw Error("Actual XML doctype/namespace/CDATA failed");
const snapshot =
	mime === "text/html"
		? `<!doctype html>${typedDocument.documentElement.outerHTML}`
		: new XMLSerializer().serializeToString(typedDocument);
writeFileSync(output, snapshot, { flag: "wx" });
writeFileSync(
	`${output}.json`,
	`${JSON.stringify({ name, resourcePath, sourceSha256: sha(html), snapshotSha256: sha(readFileSync(output)), parser, mode, mime, genuineParser: true, ownedRealm: true, doctype: typedDocument.doctype.name }, null, 2)}\n`,
	{ flag: "wx" },
);
