// Capture original WPT frame responses before authored load handlers remove frames.
import { createHash } from "node:crypto";
import { existsSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { spawnSync, execFileSync } from "node:child_process";
import { createRequire } from "node:module";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
import { validChromeDelivery } from "../harness/dom-wpt/chrome-delivery.mjs";
import {
	NEXT50_RESOURCE_FRAME_SOURCES as sources,
	NEXT50_RESOURCE_FRAME_HELPERS as helpers,
	NEXT50_RESOURCE_FRAME_CLOSURES as closures,
	NEXT50_FRAME_NAVIGATIONS as navigations,
} from "../harness/dom-wpt/next50-resource-frames.mjs";

const { values } = parseArgs({
	options: {
		chrome: { type: "string" },
		wpt: { type: "string" },
		out: { type: "string" },
	},
});
const wpt = values.wpt ?? process.env.WPT_ROOT;
if (!values.chrome || !values.out || !wpt)
	throw Error("Pass --chrome, --wpt (or WPT_ROOT), and --out");
if (existsSync(values.out)) throw Error("Output must be fresh");
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const pin = {
	version: "158.0.8127.88",
	v8: "15.8.62.31",
	executableSha256:
		"61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97",
};
if (sha(readFileSync(values.chrome)) !== pin.executableSha256)
	throw Error("Chrome executable pin mismatch");
const root = realpathSync(wpt),
	revision = execFileSync("git", ["-C", root, "rev-parse", "HEAD"], {
		encoding: "utf8",
	}).trim();
if (revision !== "e4262470e942d456c363f674c6b5eec749845aca")
	throw Error("WPT revision mismatch");
if (
	execFileSync(
		"git",
		["-C", root, "status", "--porcelain", "--untracked-files=no"],
		{ encoding: "utf8" },
	)
)
	throw Error("WPT tracked files changed");
const playwright = process.env.PLAYWRIGHT_CORE;
if (!playwright)
	throw Error("Set PLAYWRIGHT_CORE to the reviewed local package");
const require = createRequire(import.meta.url),
	playwrightVersion = require(join(playwright, "package.json")).version;
const repository = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const files = [
	"dom/nodes/Node-isEqualNode-xhtml.xhtml",
	"dom/nodes/Node-parentNode.html",
	"dom/nodes/Document-createElement.html",
	"dom/nodes/Document-createElement-namespace.html",
	"dom/nodes/ParentNode-querySelector-All.html",
	"dom/nodes/Element-matches.html",
	"dom/nodes/Element-webkitMatchesSelector.html",
];
function collectFrameMetadata() {
	const rows = [];
	Object.defineProperty(window, "__next50FrameMetadata", { value: rows });
	const seen = new WeakSet();
	const capture = (event) => {
		const frame = event.target;
		if (!(frame instanceof HTMLIFrameElement)) return;
		const doc = frame.contentDocument;
		if (!doc) throw Error("Same-origin frame metadata unavailable");
		const url = new URL(doc.URL);
		rows.push({
			path: url.pathname + url.search + url.hash,
			contentType: doc.contentType,
			compatMode: doc.compatMode,
			doctype: doc.doctype
				? {
						name: doc.doctype.name,
						publicId: doc.doctype.publicId,
						systemId: doc.doctype.systemId,
					}
				: null,
		});
	};
	const scan = () => {
		for (const frame of document.querySelectorAll("iframe"))
			if (!seen.has(frame)) {
				seen.add(frame);
				frame.addEventListener("load", capture, true);
			}
	};
	new MutationObserver(scan).observe(document, {
		subtree: true,
		childList: true,
	});
	scan();
}
const captureSource = `(${collectFrameMetadata.toString()})();`;
const preload = `import{createRequire}from'node:module';const require=createRequire(${JSON.stringify(join(playwright, "package.json"))});const{chromium}=require('playwright-core');const launch=chromium.launch;chromium.launch=async function(...args){const browser=await Reflect.apply(launch,this,args);const cdp=await browser.newBrowserCDPSession();const identity=await cdp.send('Browser.getVersion');await cdp.detach();const newPage=browser.newPage;browser.newPage=async function(...args){const page=await Reflect.apply(newPage,this,args);await page.addInitScript({content:${JSON.stringify(captureSource)}});const evaluate=page.evaluate;page.evaluate=async function(...args){const result=await Reflect.apply(evaluate,this,args);if(result&&Array.isArray(result.results)){result.frameMetadata=await Reflect.apply(evaluate,this,[()=>window.__next50FrameMetadata]);result.frameMetadataIdentity=identity;}return result;};return page;};return browser;};`;
const reports = [],
	metadata = {};
let pass = 0;
for (const file of files) {
	const expected = {
		[file]: sources[file],
		...Object.fromEntries(closures[file].map((name) => [name, helpers[name]])),
	};
	const xml = file.endsWith(".xhtml"),
		worker = join(
			repository,
			"harness/dom-wpt",
			xml ? "xml-chrome-worker.mjs" : "chrome-worker.mjs",
		);
	const args = [
		"--import",
		"data:text/javascript," + encodeURIComponent(preload),
		worker,
		root,
		file,
		...(xml ? ["/" + file] : []),
		values.chrome,
		playwright,
		JSON.stringify(expected),
	];
	const run = spawnSync(process.execPath, args, {
		encoding: "utf8",
		timeout: 45000,
		maxBuffer: 16 * 1024 * 1024,
	});
	if (run.error || run.status !== 0)
		throw Error(run.error?.message ?? run.stderr ?? "Chrome worker failed");
	const data = JSON.parse(run.stdout);
	if (
		data.browserVersion !== pin.version ||
		data.frameMetadataIdentity?.jsVersion !== pin.v8
	)
		throw Error("Live browser identity mismatch");
	if (!validChromeDelivery(data))
		throw Error("Chrome response delivery proof invalid");
	if (
		data.complete?.status !== 0 ||
		data.results.some((row) => row.status !== 0)
	)
		throw Error("Authored WPT did not pass: " + file);
	if (data.frameMetadata.length !== Object.keys(navigations[file]).length)
		throw Error("Frame metadata count mismatch: " + file);
	for (const row of data.frameMetadata) {
		const path = new URL(row.path, "http://wpt.invalid").pathname,
			hash = data.resources[path.slice(1)];
		if (hash !== navigations[file][path.slice(1)]?.sha256)
			throw Error("Observed frame resource differs from frozen input");
		const entry = {
			sha256: hash,
			mimeType: row.contentType,
			compatMode: row.compatMode,
			doctype: row.doctype,
		};
		if (
			metadata[path] &&
			JSON.stringify(metadata[path]) !== JSON.stringify(entry)
		)
			throw Error("Conflicting frame metadata");
		metadata[path] = entry;
	}
	pass += data.results.length;
	reports.push(data);
}
if (Object.keys(metadata).length !== 46 || pass !== 3530)
	throw Error("Unexpected original WPT/resource count");
const dependencies = [
	"harness/dom-wpt/chrome-worker.mjs",
	"harness/dom-wpt/xml-chrome-worker.mjs",
	"harness/dom-wpt/chrome-delivery.mjs",
	"harness/dom-wpt/resource-snapshot.mjs",
	"harness/dom-wpt/next50-resource-frames.mjs",
];
writeFileSync(
	values.out,
	JSON.stringify(
		{
			schema: 1,
			kind: "next50-authored-frame-metadata",
			pin,
			revision,
			collectorSha256: sha(readFileSync(fileURLToPath(import.meta.url))),
			captureSha256: sha(captureSource),
			dependencySha256: Object.fromEntries(
				dependencies.map((path) => [
					path,
					sha(readFileSync(join(repository, path))),
				]),
			),
			environment: {
				platform: process.platform,
				arch: process.arch,
				node: process.version,
				playwrightVersion,
				launch: "canonical WPT worker defaults: headless true",
			},
			invocation: {
				args: process.argv.slice(2),
				wpt: root,
				chrome: realpathSync(values.chrome),
			},
			totals: { variants: files.length, pass, fail: 0, resourceDocuments: 46 },
			metadata,
			reports,
		},
		null,
		2,
	) + "\n",
	{ flag: "wx" },
);
