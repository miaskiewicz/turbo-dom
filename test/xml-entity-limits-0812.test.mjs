import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { createEnvironment, setParserMode } from "../src/runtime/index.mjs";
const source = readFileSync(
	new URL(
		"../crates/turbo-dom-browser-env/src/xml_entity_limits_0812_probe.js",
		import.meta.url,
	),
	"utf8",
);
const control = JSON.parse(
	readFileSync(
		new URL(
			"../harness/dom-wpt/oracles/xml-entity-limits-0812-chrome158.json",
			import.meta.url,
		),
	),
);
assert.equal(control.chromeVersion, "158.0.8127.88");
assert.equal(
	createHash("sha256").update(source).digest("hex"),
	control.results[0].sha256,
);
for (const parser of ["native", "wasm"])
	for (const domConformance of ["chrome-158", "spec"])
		test(`${parser}/${domConformance}: XML attribute expansion keeps its documented resource deviation`, () => {
			setParserMode(parser);
			const env = createEnvironment("<!doctype html><body>", {
				domConformance,
			});
			try {
				const rows = JSON.parse(
					new Function("DOMParser", `return (${source})`)(env.window.DOMParser),
				);
				assert.equal(rows.length, 6);
				for (const [i, row] of rows.entries()) {
					const chrome = control.results[0].result[i];
					if (row.name === "large-attribute" || row.name === "large-default") {
						assert.equal(chrome.error, false);
						assert.equal(chrome.valueUnits, 3000000);
						assert.equal(row.error, true);
						assert.equal(row.entityTooBig, true);
						assert.equal(row.valueUnits, null);
					} else assert.deepEqual(row, chrome);
				}
				const original = new env.window.DOMParser().parseFromString(
					'<r a="keep"/>',
					"application/xml",
				);
				assert.equal(original.documentElement.getAttribute("a"), "keep");
				assert.equal(env.document.body.textContent, "");
			} finally {
				setParserMode(null);
			}
		});
