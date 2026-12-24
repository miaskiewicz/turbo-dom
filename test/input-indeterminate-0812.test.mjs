import { test } from "node:test";
import assert from "node:assert/strict";
import { createEnvironment } from "../src/runtime/index.mjs";

for (const domConformance of ["chrome-158", "spec"]) {
	test(`${domConformance}: input flags survive adoption and copies`, () => {
		const { document, window } = createEnvironment("<!doctype html><body>", {
			domConformance,
		});
		const target = document.implementation.createHTMLDocument("");
		const descriptor = Object.getOwnPropertyDescriptor(
			window.HTMLInputElement.prototype,
			"indeterminate",
		);
		assert.equal(descriptor.enumerable, true);
		for (const type of ["checkbox", "radio", "text"]) {
			for (const flag of [false, true]) {
				const input = document.createElement("input");
				input.type = type;
				assert.equal(input.indeterminate, false);
				input.indeterminate = flag;
				assert.equal(target.adoptNode(input), input);
				assert.equal(input.indeterminate, flag);
				assert.equal(descriptor.get.call(input), flag);
				for (const copy of [
					input.cloneNode(),
					document.importNode(input, true),
				]) {
					assert.equal(copy.indeterminate, flag);
					copy.indeterminate = !flag;
					assert.equal(input.indeterminate, flag);
				}
				document.body.append(input);
				assert.equal(input.indeterminate, flag);
				input.remove();
			}
		}
		for (const receiver of [
			{},
			document.body,
			document.createElement("textarea"),
		]) {
			assert.throws(() => descriptor.get.call(receiver), TypeError);
			assert.throws(() => descriptor.set.call(receiver, true), TypeError);
		}
	});

	test(`${domConformance}: checkboxes clear and restore private flags`, () => {
		const { document } = createEnvironment("<!doctype html><body>", {
			domConformance,
		});
		for (const initial of [false, true]) {
			for (const canceled of [false, true]) {
				const input = document.createElement("input");
				input.type = "checkbox";
				input.indeterminate = initial;
				document.body.append(input);
				input.onclick = (event) => {
					assert.equal(input.checked, true);
					assert.equal(input.indeterminate, false);
					input.indeterminate = true;
					if (canceled) event.preventDefault();
				};
				input.click();
				assert.equal(input.checked, !canceled);
				assert.equal(input.indeterminate, canceled ? initial : true);
				input.remove();
			}
		}
	});

	test(`${domConformance}: activation trust stays private`, () => {
		const { document, window } = createEnvironment(
			"<!doctype html><body><input type=checkbox>",
			{ domConformance },
		);
		const input = document.querySelector("input");
		const rows = [];
		for (const type of ["click", "input", "change"]) {
			input.addEventListener(type, (event) =>
				rows.push([type, event.isTrusted, event.composed]),
			);
		}
		input.click();
		assert.deepEqual(rows, [
			["click", false, true],
			["input", true, true],
			["change", true, false],
		]);
		rows.length = 0;
		input.dispatchEvent(new window.Event("input"));
		assert.deepEqual(rows, [["input", false, false]]);
	});
}
