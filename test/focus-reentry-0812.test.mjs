import { test } from "node:test";
import assert from "node:assert/strict";
import { createEnvironment } from "../src/runtime/index.mjs";

for (const domConformance of ["chrome-158", "spec"]) {
	for (const clear of [false, true]) {
		test(`${domConformance}: focus reentry ${clear ? "cleared" : "retained"}`, () => {
			const { document, window } = createEnvironment(
				"<!doctype html><body><input id=a><input id=b><input id=c>",
				{ domConformance },
			);
			const [a, b, c] = document.querySelectorAll("input");
			b.focus();
			const rows = [];
			for (const type of ["blur", "focus", "focusin", "focusout"])
				document.addEventListener(
					type,
					(e) =>
						rows.push([
							e.type,
							e.target.id,
							e.relatedTarget?.id ?? null,
							e.isTrusted,
						]),
					true,
				);
			b.addEventListener(
				"blur",
				() => {
					c.focus();
					if (clear) c.blur();
				},
				{ once: true },
			);
			a.focus();
			const start = [
				["blur", "b", "a", true],
				["focus", "c", null, true],
				["focusin", "c", null, true],
			];
			assert.equal(document.activeElement.id, clear ? "a" : "c");
			assert.deepEqual(
				rows,
				clear
					? [
							...start,
							["blur", "c", null, true],
							["focusout", "c", null, true],
							["focusout", "b", "a", true],
							["focus", "a", "b", true],
							["focusin", "a", "b", true],
						]
					: [...start, ["focusout", "b", null, true]],
			);
			let trusted;
			a.addEventListener(
				"focus",
				(e) => {
					trusted = e.isTrusted;
				},
				{ once: true },
			);
			a.dispatchEvent(new window.FocusEvent("focus"));
			assert.equal(trusted, false);
		});
	}
}
