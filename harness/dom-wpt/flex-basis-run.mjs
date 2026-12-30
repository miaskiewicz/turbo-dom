// Original static CSS WPTs through npm, then real native full-page pixels.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
import {
	nativeCommandTail,
	recordNativeCommand,
} from "./flex-basis-command.mjs";
import { caseSnapshotName } from "./flex-basis-paths.mjs";

const { values } = parseArgs({
	options: {
		"raster-tests": { type: "string" },
		"raster-sha256": { type: "string" },
		out: { type: "string" },
	},
});
assert(
	values["raster-tests"] && values["raster-sha256"] && values.out,
	"Pass --raster-tests, --raster-sha256 and fresh --out",
);
const root = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const binary = resolve(values["raster-tests"]),
	out = resolve(values.out);
const sha = (value) => createHash("sha256").update(value).digest("hex");
assert.equal(sha(readFileSync(binary)), values["raster-sha256"]);
assert(!existsSync(out), "Output exists");
mkdirSync(out, { recursive: true });
const directory = join(
	root,
	"crates/turbo-dom-raster/tests/fixtures/wpt-flex-basis",
);
const manifest = JSON.parse(readFileSync(join(directory, "manifest.json")));
function run(command, args, env = process.env) {
	const result = spawnSync(command, args, {
		cwd: root,
		encoding: "utf8",
		env,
		timeout: 60000,
	});
	assert.equal(result.error, undefined, String(result.error));
	assert.equal(result.status, 0, `${result.stdout}\n${result.stderr}`);
	return result.stdout;
}
const rows = [];
for (const parser of ["native", "wasm"])
	for (const mode of ["chrome", "spec"])
		for (const entry of manifest.cases) {
			const row = { parser, mode, source: entry.source };
			for (const key of ["source", "reference"]) {
				const name = entry[key],
					output = join(
						out,
						caseSnapshotName(parser, mode, entry.source, key, name),
					);
				run(process.execPath, [
					join(root, "harness/dom-wpt/flex-basis-npm-host.mjs"),
					join(directory, name),
					mode,
					parser,
					output,
				]);
				row[key === "source" ? "snapshot" : "referenceSnapshot"] = output;
				row[key === "source" ? "identity" : "referenceIdentity"] = JSON.parse(
					readFileSync(`${output}.json`),
				);
			}
			rows.push(row);
		}
writeFileSync(
	join(out, "snapshots.json"),
	`${JSON.stringify(rows, null, 2)}\n`,
);
const nativeReceipt = recordNativeCommand(
	binary,
	[
		"--ignored",
		"--exact",
		"flex_basis_wpt_tests::flex_basis_npm_snapshots_match_chrome158",
		"--nocapture",
	],
	{
		cwd: root,
		env: {
			...process.env,
			TURBO_DOM_FLEX_WPT_SNAPSHOTS: out,
			TURBO_DOM_FLEX_WPT_REPORT: join(out, "pixels.json"),
		},
		stdout: join(out, "native-test.log"),
		stderr: join(out, "native-test.stderr.log"),
		receipt: join(out, "native-command.json"),
		identity: { rasterTestSha256: values["raster-sha256"] },
	},
);
assert.equal(nativeReceipt.error, null, JSON.stringify(nativeReceipt.error));
assert.equal(
	nativeReceipt.status,
	0,
	nativeCommandTail(nativeReceipt.stderr.path),
);
assert.match(
	nativeCommandTail(nativeReceipt.stdout.path),
	/1 passed; 0 failed/,
);
writeFileSync(
	join(out, "results.json"),
	`${JSON.stringify({ passed: rows.length, parserModes: ["native", "wasm"], conformanceModes: ["chrome", "spec"], viewport: [800, 1200], rasterTestSha256: values["raster-sha256"], domExpansionCredit: 0, limitation: "npm DOM serialization plus real native static paint; no npm live geometry claim." }, null, 2)}\n`,
);
console.log(JSON.stringify({ passed: rows.length, failed: 0 }));
