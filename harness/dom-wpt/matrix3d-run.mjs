// Original static CSS WPTs through npm, then real native full-page pixels.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const { values } = parseArgs({
	options: {
		"raster-example": { type: "string" },
		"raster-sha256": { type: "string" },
		out: { type: "string" },
	},
});
assert(
	values["raster-example"] && values["raster-sha256"] && values.out,
	"Pass --raster-example, --raster-sha256 and fresh --out",
);
const root = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const binary = resolve(values["raster-example"]),
	out = resolve(values.out);
const sha = (value) => createHash("sha256").update(value).digest("hex");
assert.equal(sha(readFileSync(binary)), values["raster-sha256"]);
assert(!existsSync(out), "Output exists");
mkdirSync(out, { recursive: true });
const directory = join(
	root,
	"crates/turbo-dom-raster/tests/fixtures/wpt-matrix3d",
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
			const row = { parser, mode, source: entry.source, files: {} };
			for (const name of [
				entry.source,
				...entry.relations.map((relation) => relation.reference),
			]) {
				const output = join(out, `${parser}-${mode}-${name}`);
				if (!existsSync(output))
					run(process.execPath, [
						join(root, "harness/dom-wpt/matrix3d-npm-host.mjs"),
						join(directory, name),
						mode,
						parser,
						output,
					]);
				row.files[name] = {
					snapshot: output,
					identity: JSON.parse(readFileSync(`${output}.json`)),
				};
			}
			rows.push(row);
		}
writeFileSync(
	join(out, "snapshots.json"),
	`${JSON.stringify(rows, null, 2)}\n`,
);
const result = spawnSync(binary, ["npm"], {
	cwd: root,
	encoding: "utf8",
	env: { ...process.env, TURBO_DOM_MATRIX3D_WPT_SNAPSHOTS: out },
	timeout: 60000,
});
writeFileSync(
	join(out, "native-diagnostic.log"),
	`${result.stdout || ""}\n${result.stderr || ""}\n${result.error || ""}`,
);
const pass = result.error === undefined && result.status === 0;
writeFileSync(
	join(out, "results.json"),
	`${JSON.stringify({ rows: rows.length, pass, status: pass ? "PASS" : "FAIL", exit: result.status, parserModes: ["native", "wasm"], conformanceModes: ["chrome", "spec"], viewport: [800, 600], rasterExampleSha256: values["raster-sha256"], domExpansionCredit: 0, limitation: "Explicit strict diagnostic; unsupported paint or harness errors remain nonzero. No npm live geometry claim." }, null, 2)}\n`,
);
console.log(JSON.stringify({ rows: rows.length, pass, exit: result.status }));
if (!pass) process.exitCode = result.status || 1;
