// Deliver the unchanged source/reference pair in four fresh npm modes.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
	closeSync,
	existsSync,
	fstatSync,
	mkdirSync,
	openSync,
	readFileSync,
	readSync,
	writeFileSync,
} from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const { values } = parseArgs({
	options: {
		"raster-probe": { type: "string" },
		"raster-sha256": { type: "string" },
		out: { type: "string" },
	},
});
assert(values["raster-probe"] && values["raster-sha256"] && values.out);
const root = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const binary = resolve(values["raster-probe"]);
const out = resolve(values.out);
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
assert.equal(sha(readFileSync(binary)), values["raster-sha256"]);
assert(!existsSync(out), "Fresh output directory required");
mkdirSync(out, { recursive: true });
const directory = join(
	root,
	"crates/turbo-dom-raster/tests/fixtures/wpt-intrinsic-clone",
);
const manifestBytes = readFileSync(join(directory, "manifest.json"));
const manifest = JSON.parse(manifestBytes);
assert.equal(manifest.cases.length, 1);
assert.deepEqual(manifest.runtimeResources, []);
function tail(file) {
	const descriptor = openSync(file, "r");
	try {
		const size = fstatSync(descriptor).size;
		const buffer = Buffer.alloc(Math.min(size, 4096));
		readSync(descriptor, buffer, 0, buffer.length, size - buffer.length);
		return buffer.toString("utf8");
	} finally {
		closeSync(descriptor);
	}
}
function run(name, command, args, env = process.env, requireSuccess = true) {
	const stdout = join(out, `${name}.stdout`);
	const stderr = join(out, `${name}.stderr`);
	const descriptors = [openSync(stdout, "wx"), openSync(stderr, "wx")];
	let result;
	try {
		result = spawnSync(command, args, {
			cwd: root,
			env,
			timeout: 60000,
			stdio: ["ignore", descriptors[0], descriptors[1]],
		});
	} finally {
		for (const descriptor of descriptors) closeSync(descriptor);
	}
	writeFileSync(
		join(out, `${name}.command.json`),
		`${JSON.stringify(
			{
				command,
				args,
				status: result.status,
				signal: result.signal,
				error: result.error?.message ?? null,
				stdout,
				stderr,
				stdoutTail: tail(stdout),
				stderrTail: tail(stderr),
			},
			null,
			2,
		)}\n`,
		{ flag: "wx" },
	);
	assert.equal(result.error, undefined, result.error?.message);
	if (requireSuccess)
		assert.equal(result.status, 0, `Failure retained: ${name}`);
	return result;
}
const rows = [];
for (const parser of ["native", "wasm"]) {
	for (const mode of ["chrome", "spec"]) {
		const row = { parser, mode };
		for (const key of ["source", "reference"]) {
			const name = manifest.cases[0][key];
			const snapshot = join(out, `${parser}-${mode}-${key}.html`);
			run(`${parser}-${mode}-${key}`, process.execPath, [
				join(root, "harness/dom-wpt/intrinsic-clone-npm-host.mjs"),
				join(directory, name),
				mode,
				parser,
				snapshot,
			]);
			row[key] = snapshot;
			row[`${key}Identity`] = JSON.parse(readFileSync(`${snapshot}.json`));
		}
		rows.push(row);
	}
}
const snapshots = join(out, "snapshots.json");
writeFileSync(snapshots, `${JSON.stringify(rows, null, 2)}\n`, { flag: "wx" });
writeFileSync(
	join(out, "inputs.json"),
	`${JSON.stringify(
		{
			rasterProbe: binary,
			rasterSha256: values["raster-sha256"],
			manifestSha256: sha(manifestBytes),
			runnerSha256: sha(readFileSync(new URL(import.meta.url))),
			rows: rows.length,
			scope:
				"One scriptless CSS reftest delivered in four genuine modes; no WPT testharness or new DOM credit",
		},
		null,
		2,
	)}\n`,
	{ flag: "wx" },
);
const rasterOutcome = run(
	"raster",
	binary,
	[],
	{
		...process.env,
		PR695_WPT_SNAPSHOTS: snapshots,
		PR695_WPT_OUT: join(out, "raster"),
	},
	false,
);
const report = JSON.parse(readFileSync(join(out, "raster/report.json")));
assert.equal(report.deliveries.length, 4);
assert.equal(report.originalWptTests, 1);
for (const delivery of report.deliveries)
	assert.equal(delivery.referenceFidelity.pass, true);
assert.equal(sha(readFileSync(binary)), values["raster-sha256"]);
assert.equal(
	rasterOutcome.status,
	0,
	"Original reftest raw failure retained in raster/report.json",
);
assert.equal(report.pass, true);
