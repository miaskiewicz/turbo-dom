import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { createEnvironment } from "../src/runtime/index.mjs";
const control = JSON.parse(
	readFileSync(
		new URL(
			"../harness/dom-wpt/oracles/focus-reentry-chrome158.json",
			import.meta.url,
		),
	),
);
assert.equal(control.chromeVersion, "158.0.8127.88");
assert.equal(
	control.chromeExecutableSha256,
	"61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97",
);
assert.equal(
	createHash("sha256")
		.update(
			readFileSync(new URL("../" + control.collector.path, import.meta.url)),
		)
		.digest("hex"),
	control.collector.sha256,
);
for (const domConformance of ["chrome-158", "spec"])
	for (const [handlerIndex, handler] of ["blur", "focusout"].entries())
		for (const clear of [false, true]) {
			test(`${domConformance}: ${handler} reentry ${clear ? "cleared" : "retained"}`, () => {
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
					handler,
					() => {
						c.focus();
						if (clear) c.blur();
					},
					{ once: true },
				);
				a.focus();
				assert.deepEqual(
					{ active: document.activeElement.id, rows },
					control.results[handlerIndex * 2 + Number(clear)],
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
