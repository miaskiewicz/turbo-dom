import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { caseSnapshotName } from "./flex-basis-paths.mjs";

test("shared original XML references emit separate exclusive case outputs", () => {
	const directory = mkdtempSync(join(tmpdir(), "flex-wpt-reference-paths-"));
	const resource = "ref-filled-green-100px-square.xht";
	const bytes = readFileSync(
		new URL(
			`../../crates/turbo-dom-raster/tests/fixtures/wpt-flex-basis/${resource}`,
			import.meta.url,
		),
	);
	try {
		const paths = ["flex-basis-001.html", "flex-basis-002.html"].map((source) =>
			join(
				directory,
				caseSnapshotName("native", "chrome", source, "reference", resource),
			),
		);
		assert.notEqual(paths[0], paths[1]);
		for (const path of paths) writeFileSync(path, bytes, { flag: "wx" });
		for (const path of paths) assert.deepEqual(readFileSync(path), bytes);
		assert.throws(() => writeFileSync(paths[0], bytes, { flag: "wx" }), {
			code: "EEXIST",
		});
		assert.notEqual(
			caseSnapshotName("native", "chrome", resource, "source", resource),
			caseSnapshotName("native", "chrome", resource, "reference", resource),
		);
	} finally {
		rmSync(directory, { recursive: true, force: true });
	}
});
