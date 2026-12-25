import { createRequire } from "node:module";
import { readFileSync, writeFileSync, existsSync } from "node:fs";
import { createHash } from "node:crypto";
import { spawnSync } from "node:child_process";
import { fileURLToPath, pathToFileURL } from "node:url";
import assert from "node:assert/strict";

const cases = ["ordinary", "numeric-escape", "literal-collision", "templates"];
function fixture(name) {
	const cell =
		name === "ordinary"
			? '<i a="x">ok</i>'
			: name === "numeric-escape"
				? '<i a="&#983040;">&#xF0000;</i>'
				: name === "literal-collision"
					? '<i a="\u{f0000}">\u{f0000}</i><!--\u{f0000}p data-->'
					: '<template><i a="&#xF0000;">\u{f0000}</i></template>';
	return '<!doctype html><?p a="1"?><body>' + cell.repeat(20000) + "</body>";
}
function digest(value) {
	return createHash("sha256")
		.update(
			JSON.stringify(value, (_key, item) =>
				ArrayBuffer.isView(item) ? Array.from(item) : item,
			),
		)
		.digest("hex");
}
function sample(artifact, name) {
	const parser = createRequire(import.meta.url)(artifact),
		html = fixture(name);
	const measure = () => {
		const cpu = process.cpuUsage(),
			start = performance.now();
		const result = parser.parseBuffer(html);
		return {
			result,
			wallMs: performance.now() - start,
			cpu: process.cpuUsage(cpu),
		};
	};
	globalThis.gc();
	const cold = measure();
	for (let i = 0; i < 5; i++) parser.parseBuffer(html);
	globalThis.gc();
	const warm = [];
	for (let i = 0; i < 15; i++) {
		const row = measure();
		warm.push({ wallMs: row.wallMs, cpu: row.cpu });
	}
	const resource = process.resourceUsage();
	return {
		name,
		inputBytes: Buffer.byteLength(html),
		cold: { wallMs: cold.wallMs, cpu: cold.cpu },
		warm,
		maxRSS: resource.maxRSS,
		outputSha256: digest(cold.result),
	};
}
function study(baseline, candidate, out) {
	if (existsSync(out)) throw Error("Use a fresh output path");
	const artifacts = { A: baseline, B: candidate },
		rows = [];
	for (const [index, variant] of [..."ABBABAAB"].entries())
		for (const name of cases) {
			const child = spawnSync(
				process.execPath,
				[
					"--expose-gc",
					fileURLToPath(import.meta.url),
					"--sample",
					artifacts[variant],
					name,
				],
				{ encoding: "utf8", timeout: 120000 },
			);
			assert.equal(child.status, 0, child.stderr);
			const row = JSON.parse(child.stdout);
			rows.push({ position: index + 1, variant, ...row });
			console.log(
				`${index + 1} ${variant} ${name} ${row.cold.wallMs.toFixed(3)} ms`,
			);
		}
	for (const name of cases)
		assert.equal(
			new Set(
				rows.filter((row) => row.name === name).map((row) => row.outputSha256),
			).size,
			1,
			`${name}: output drift`,
		);
	const sha = (path) =>
		createHash("sha256").update(readFileSync(path)).digest("hex");
	writeFileSync(
		out,
		JSON.stringify(
			{
				schema: 1,
				design:
					"ABBABAAB, fresh process per case/position; module loading and input construction outside timings; cold=first parse, warm=15 parses after five primes and GC; maxRSS=whole measured process before output digest, Node native units",
				node: process.version,
				driverSha256: sha(fileURLToPath(import.meta.url)),
				artifacts: Object.fromEntries(
					Object.entries(artifacts).map(([key, path]) => [
						key,
						{ path, sha256: sha(path) },
					]),
				),
				rows,
			},
			null,
			2,
		) + "\n",
	);
}
if (
	process.argv[1] &&
	pathToFileURL(process.argv[1]).href === import.meta.url
) {
	if (process.argv[2] === "--sample")
		console.log(JSON.stringify(sample(process.argv[3], process.argv[4])));
	else study(...process.argv.slice(2));
}
