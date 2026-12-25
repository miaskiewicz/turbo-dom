import { createHash } from "node:crypto";
import { readFileSync, writeFileSync, existsSync } from "node:fs";
import { createRequire } from "node:module";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (
	!values.chrome ||
	!values.out ||
	existsSync(values.out) ||
	!process.env.PLAYWRIGHT_CORE
)
	throw Error("Pass --chrome, fresh --out and PLAYWRIGHT_CORE");
const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const pin = JSON.parse(
	readFileSync(resolve(root, "scripts/agent/chrome-oracle-pin.json")),
);
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
if (sha(readFileSync(values.chrome)) !== pin.executable_sha256)
	throw Error("Unreviewed Chrome executable");
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_CORE);
const browser = await chromium.launch({
	executablePath: resolve(values.chrome),
	headless: true,
});
try {
	if ((await browser.version()) !== pin.version)
		throw Error("Chrome version mismatch");
	const results = [];
	for (const name of ["tokenlist_index_0812_probe.js"]) {
		const probePath = resolve(root, "crates/turbo-dom-browser-env/src", name),
			probe = readFileSync(probePath, "utf8");
		const page = await browser.newPage();
		try {
			await page.setContent("<!doctype html><body>");
			results.push({
				probe: name,
				sha256: sha(readFileSync(probePath)),
				result: JSON.parse(await page.evaluate(probe)),
			});
		} finally {
			await page.close();
		}
	}
	const rows = results[0].result;
	const definition = rows.find(
		(row) => row.data === "a" && row.key === "0" && row.descriptor === 3,
	);
	const objectDefinition = rows.find(
		(row) =>
			row.route === "object-define" && row.key === "0" && row.descriptor === 3,
	);
	const controls = [
		{
			id: "readonly-tokenlist-mutations",
			test: { kind: "direct", id: "native-tokenlist-index-mutations" },
			standardExpected: {
				reflectDefine: false,
				reflectSet: false,
				objectDefine: "TypeError",
				strictSet: "TypeError",
			},
			chromeObserved: {
				reflectDefine: definition.result,
				reflectSet: rows.find((row) => row.route === "set").result,
				objectDefine: objectDefinition.error,
				strictSet: rows.find((row) => row.route === "strict-set").error,
			},
		},
	];
	writeFileSync(
		resolve(values.out),
		JSON.stringify(
			{
				schema: 1,
				chromeVersion: pin.version,
				chromeExecutableSha256: pin.executable_sha256,
				collector: {
					path: "scripts/tokenlist-0812-chrome-control.mjs",
					sha256: sha(readFileSync(fileURLToPath(import.meta.url))),
				},
				results,
				controls,
			},
			null,
			2,
		) + "\n",
	);
} finally {
	await browser.close();
}
