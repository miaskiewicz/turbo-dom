import { test } from "node:test";
import assert from "node:assert/strict";
import { createEnvironment, Element } from "../src/runtime/index.mjs";

for (const domConformance of ["chrome-158", "spec"]) {
	test(`${domConformance}: contentEditable reflects ASCII keywords and rejects invalid setters`, () => {
		const { document } = createEnvironment("<body>", { domConformance });
		const element = document.createElement("div");
		for (const keyword of ["true", "false", "plaintext-only"]) {
			element.setAttribute("contenteditable", keyword.toUpperCase());
			assert.equal(element.contentEditable, keyword);
			element.contentEditable = keyword.toUpperCase();
			assert.equal(element.getAttribute("contenteditable"), keyword);
		}
		element.contentEditable = "INHERIT";
		assert.equal(element.getAttribute("contenteditable"), null);
		assert.equal(element.contentEditable, "inherit");
		element.setAttribute("contenteditable", "");
		assert.equal(element.contentEditable, "true");
		for (const invalid of [
			"",
			"falſe",
			"plaıntext-only",
			"plaİntext-only",
			"bogus",
		]) {
			assert.throws(
				() => {
					element.contentEditable = invalid;
				},
				{ name: "SyntaxError" },
			);
			element.setAttribute("contenteditable", invalid);
			assert.equal(
				element.contentEditable,
				invalid === "" ? "true" : "inherit",
			);
		}
		assert.throws(() => {
			element.contentEditable = Symbol("bad");
		}, TypeError);
		for (const name of ["contentEditable", "isContentEditable"]) {
			const descriptor = Object.getOwnPropertyDescriptor(
				Element.prototype,
				name,
			);
			assert.throws(() => Reflect.apply(descriptor.get, {}, []), TypeError);
			if (descriptor.set)
				assert.throws(
					() => Reflect.apply(descriptor.set, {}, ["true"]),
					TypeError,
				);
		}
	});
	test(`${domConformance}: editable inheritance follows live private attributes and parent links`, () => {
		const { document } = createEnvironment(
			"<body><div id=a><span id=b></span></div><div id=c></div>",
			{ domConformance },
		);
		const a = document.getElementById("a"),
			b = document.getElementById("b"),
			c = document.getElementById("c");
		assert.equal(b.isContentEditable, false);
		a.contentEditable = "true";
		assert.equal(b.isContentEditable, true);
		b.contentEditable = "false";
		assert.equal(b.isContentEditable, false);
		b.contentEditable = "inherit";
		assert.equal(b.isContentEditable, true);
		a.contentEditable = "plaintext-only";
		assert.equal(b.isContentEditable, true);
		c.append(b);
		assert.equal(b.isContentEditable, false);
		c.setAttribute("contenteditable", "TrUe");
		assert.equal(b.isContentEditable, true);
		c.removeAttribute("contenteditable");
		assert.equal(b.isContentEditable, false);
		b.setAttribute("contenteditable", "false");
		assert.equal(b.isContentEditable, false);
		let reads = 0;
		Object.defineProperty(a, "getAttribute", {
			get() {
				reads++;
				throw Error("guest getter");
			},
		});
		a.contentEditable = "TRUE";
		assert.equal(a.contentEditable, "true");
		assert.equal(a.isContentEditable, true);
		a.contentEditable = "inherit";
		assert.equal(a.isContentEditable, false);
		assert.equal(reads, 0);
		const orphan = new Element(null, "div", "");
		assert.equal(orphan.matches(":focus"), false);
		assert.equal(orphan.matches(":focus-within"), false);
	});
}
