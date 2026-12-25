import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { createEnvironment } from "../src/runtime/index.mjs";
const control = JSON.parse(
	readFileSync(
		new URL(
			"../crates/turbo-dom/src/rtdom/pi_order_large_0812_chrome158.json",
			import.meta.url,
		),
	),
);
const digest = (names) =>
	createHash("sha256").update(names.join("\0")).digest("hex");
for (const domConformance of ["spec", "chrome-158"])
	test(`${domConformance}: public PI large order survives cloning and data reassignment`, () => {
		const { document } = createEnvironment("<!doctype html><body>", {
			domConformance,
		});
		for (const row of control.rows.filter((row) => row.route === "initial")) {
			const names = Array.from({ length: row.count }, (_, i) => `a${i}`),
				data = names.map((name, i) => `${name}="${i}"`).join(" ");
			const expected = domConformance === "spec" ? digest(names) : row.sha256;
			const pi = document.createProcessingInstruction("p", data);
			assert.equal(pi.getAttributeNames().length, row.count);
			assert.equal(
				digest(pi.getAttributeNames()),
				expected,
				`${row.count}: initial`,
			);
			assert.equal(
				digest(pi.cloneNode().getAttributeNames()),
				expected,
				`${row.count}: clone`,
			);
			pi.data = data;
			assert.equal(
				digest(pi.getAttributeNames()),
				expected,
				`${row.count}: reassignment`,
			);
		}
	});
