import { readFileSync, writeFileSync, existsSync, mkdirSync } from "node:fs";
import { createHash } from "node:crypto";
import { gzipSync } from "node:zlib";
import { dirname, resolve, relative } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
const { values } = parseArgs({
	options: {
		input: { type: "string" },
		out: { type: "string" },
		archive: { type: "string" },
	},
});
if (
	!values.input ||
	!values.out ||
	!values.archive ||
	existsSync(values.out) ||
	existsSync(values.archive)
)
	throw Error("Pass input and fresh output/archive paths");
const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const bytes = readFileSync(values.input),
	control = JSON.parse(bytes);
const pin = JSON.parse(
	readFileSync(resolve(root, "scripts/agent/chrome-oracle-pin.json")),
);
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
if (
	control.chromeVersion !== pin.version ||
	control.chromeExecutableSha256 !== pin.executable_sha256
)
	throw Error("Chrome identity drift");
if (
	sha(readFileSync(resolve(root, control.collector.path))) !==
	control.collector.sha256
)
	throw Error("Collector source drift");
const entry = control.results[0];
if (
	entry.probe !== "pi_order_large_0812_probe.js" ||
	sha(
		readFileSync(
			resolve(root, "crates/turbo-dom-browser-env/src", entry.probe),
		),
	) !== entry.sha256
)
	throw Error("Probe source drift");
const rows = entry.result.map((row) => {
	if (
		!Number.isSafeInteger(row.count) ||
		row.count < 1 ||
		row.names.length !== row.count ||
		new Set(row.names).size !== row.count
	)
		throw Error("Incomplete order control");
	return {
		count: row.count,
		route: row.route,
		first: row.names.slice(0, 16),
		last: row.names.slice(-16),
		sha256: sha(row.names.join("\0")),
	};
});
const compressed = gzipSync(bytes, { mtime: 0 });
mkdirSync(dirname(values.archive), { recursive: true });
writeFileSync(values.archive, compressed);
writeFileSync(
	values.out,
	JSON.stringify(
		{
			schema: 1,
			chromeVersion: control.chromeVersion,
			chromeExecutableSha256: control.chromeExecutableSha256,
			collector: control.collector,
			probe: {
				path: "crates/turbo-dom-browser-env/src/" + entry.probe,
				sha256: entry.sha256,
			},
			raw: {
				path: relative(root, resolve(values.archive)),
				sha256: sha(bytes),
				gzipSha256: sha(compressed),
			},
			derivation: {
				path: "scripts/summarize-pi-order-control.mjs",
				sha256: sha(readFileSync(fileURLToPath(import.meta.url))),
			},
			rows,
		},
		null,
		2,
	) + "\n",
);
