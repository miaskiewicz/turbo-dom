import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { createEnvironment } from "../src/runtime/index.mjs";
import { rangeDisplayString } from "../src/runtime/range-serialization.mjs";
const oracle = JSON.parse(
	readFileSync(
		new URL(
			"../harness/dom-wpt/oracles/selection-range-final-0812-chrome158.json",
			import.meta.url,
		),
	),
);
assert.equal(oracle.chromeVersion, "158.0.8127.88");
const probe = readFileSync(
	new URL(
		"../crates/turbo-dom-browser-env/src/range_serialization_0812_probe.js",
		import.meta.url,
	),
);
assert.equal(
	createHash("sha256").update(probe).digest("hex"),
	oracle.results[1].sha256,
);

test("range display preserves bounded decimal integer and fraction rules", () => {
	for (const row of oracle.results[1].result)
		assert.equal(
			rangeDisplayString(row.attrs.value),
			row.value,
			row.attrs.value,
		);
});

test("range display ignores replaced host number and BigInt helpers", () => {
	const min = Math.min,
		numberString = BigInt.prototype.toString;
	let calls = 0,
		actual;
	try {
		Math.min = BigInt.prototype.toString = () => {
			calls++;
			throw Error("guest");
		};
		actual = rangeDisplayString("0.30000000000000004");
	} finally {
		Math.min = min;
		BigInt.prototype.toString = numberString;
	}
	assert.equal(actual, "0.3");
	assert.equal(calls, 0);
});

for (const domConformance of ["chrome-158", "spec"]) {
	test(`${domConformance}: public range value serialization`, () => {
		const env = createEnvironment("<!doctype html><body>", { domConformance });
		try {
			for (const row of oracle.results[1].result) {
				const input = env.document.createElement("input");
				input.type = "range";
				for (const name of ["min", "max", "step"])
					input.setAttribute(name, row.attrs[name]);
				input.value = row.attrs.value;
				assert.equal(
					input.value,
					domConformance === "spec" ? row.attrs.value : row.value,
					JSON.stringify(row.attrs),
				);
				assert.equal(input.valueAsNumber, Number(input.value));
				assert.equal(input.validity.stepMismatch, false);
			}
		} finally {
			env.reset();
		}
	});
}

test("the prior serialization follow-up controls now match Chrome", () => {
	const old = JSON.parse(
		readFileSync(
			new URL("./fixtures/range-decimal/chrome158.json", import.meta.url),
		),
	);
	const env = createEnvironment("<!doctype html><body>");
	try {
		for (const row of old.serializationFollowUp) {
			const input = env.document.createElement("input");
			for (const [key, value] of Object.entries(row.attrs))
				input.setAttribute(key, value);
			input.value = row.value;
			assert.equal(input.value, row.expected, row.value);
		}
	} finally {
		env.reset();
	}
});
