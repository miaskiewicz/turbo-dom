// Original WPT scripts in genuine npm adapters; compare real native bitmap output.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const { values } = parseArgs({
	options: {
		raster: { type: "string" },
		"raster-sha256": { type: "string" },
		out: { type: "string" },
	},
});
assert(
	values.raster && values["raster-sha256"] && values.out,
	"Pass --raster, --raster-sha256 and fresh --out",
);
const root = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const raster = resolve(values.raster),
	out = resolve(values.out);
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
assert.equal(sha(readFileSync(raster)), values["raster-sha256"]);
assert(!existsSync(out), "Output already exists");
mkdirSync(out, { recursive: true });
const directory = join(
	root,
	"crates/turbo-dom-raster/tests/fixtures/wpt-fixed-origin",
);
const manifest = JSON.parse(readFileSync(join(directory, "manifest.json")));
for (const [file, record] of Object.entries(manifest.resources))
	assert.equal(
		sha(readFileSync(join(directory, file.split("/").at(-1)))),
		record.sha256,
	);
const css = join(out, "empty.css");
writeFileSync(css, "");
const reference = join(directory, "containing-block-dynamic-1-ref.html");
function run(command, args) {
	const result = spawnSync(command, args, {
		cwd: root,
		encoding: "utf8",
		timeout: 30000,
	});
	assert.equal(result.error, undefined, String(result.error));
	assert.equal(result.status, 0, result.stderr);
}
function compare(html, destination) {
	run(raster, [html, reference, css, destination]);
	const report = JSON.parse(readFileSync(join(destination, "report.json")));
	assert.equal(report.renderer.executable_sha256, values["raster-sha256"]);
	assert.equal(report.metrics.compared_pixels, 800 * 600);
	return report;
}
const results = [];
for (const parser of ["native", "wasm"])
	for (const mode of ["chrome", "spec"])
		for (const suffix of ["a", "b"]) {
			const name = `transform-containing-block-dynamic-1${suffix}.html`;
			const html = join(out, `${parser}-${mode}-${name}`);
			run(process.execPath, [
				join(root, "harness/dom-wpt/fixed-static-origin-npm-host.mjs"),
				join(directory, name),
				mode,
				parser,
				html,
			]);
			const report = compare(html, `${html}.pixels`);
			assert.equal(
				report.metrics.changed_pixels,
				0,
				`${parser}/${mode}/${name}`,
			);
			results.push({
				parser,
				mode,
				name,
				changedPixels: 0,
				host: JSON.parse(readFileSync(`${html}.json`)),
				rgbaSha256: report.before.rgba_sha256,
			});
		}
const negative = join(out, "negative.html");
writeFileSync(
	negative,
	readFileSync(reference, "utf8").replace("top: 150px", "top: 151px"),
);
const negativeReport = compare(negative, join(out, "negative.pixels"));
assert(
	negativeReport.metrics.changed_pixels > 0,
	"Pixel failure delivery control did not fail",
);
writeFileSync(
	join(out, "results.json"),
	`${JSON.stringify({ revision: manifest.revision, results, negativeChangedPixels: negativeReport.metrics.changed_pixels, rasterSha256: values["raster-sha256"], domExpansionCredit: 0, limitation: "Original DOM mutations and real static bitmap capture; not npm live geometry or a complete WPT layout engine." }, null, 2)}\n`,
);
console.log(
	JSON.stringify({
		passed: results.length,
		failed: 0,
		negativeChangedPixels: negativeReport.metrics.changed_pixels,
	}),
);
