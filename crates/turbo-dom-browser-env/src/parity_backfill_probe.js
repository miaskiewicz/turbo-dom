(async () => {
	const result = {};
	const attempt = (fn) => {
		try {
			return fn();
		} catch (e) {
			return e.name;
		}
	};
	const streamHost = document.createElement("div");
	const writer = streamHost.streamAppendHTMLUnsafe().getWriter();
	await writer.write("<b id=first>one");
	const first = streamHost.firstChild;
	const before = streamHost.innerHTML;
	await writer.write("two</b><i>three</i>");
	await writer.close();
	result.streaming = [
		before,
		streamHost.innerHTML,
		first === streamHost.firstChild,
	];

	const template = document.createElement("template");
	template.innerHTML = "<i>old</i>";
	const tw = template.streamHTMLUnsafe().getWriter();
	await tw.write("<b>new</b>");
	await tw.close();
	result.template = template.innerHTML;

	const reads = [];
	const stream = streamHost.streamAppendHTMLUnsafe({
		get sanitizer() {
			reads.push("sanitizer");
			return undefined;
		},
	});
	const atOpen = reads.slice();
	await stream.getWriter().close();
	result.streamOptions = [
		atOpen,
		reads,
		attempt(() => {
			streamHost.streamAppendHTMLUnsafe({ sanitizer: 1 });
			return "accepted";
		}),
	];

	const logs = [];
	const input = (name, value) => ({
		toString() {
			logs.push(name);
			return value;
		},
	});
	attempt(() => streamHost.appendHTMLUnsafe(input("html", "x"), 1));
	const htmlOrder = logs.splice(0);
	URL.canParse(
		input("input", "https://a.test/"),
		input("base", "https://b.test/"),
	);
	const canParseOrder = logs.splice(0);
	URL.parse(
		input("input", "https://a.test/"),
		input("base", "https://b.test/"),
	);
	const parseOrder = logs.splice(0);
	attempt(() => new TextEncoder().encodeInto(input("source", "x"), {}));
	result.conversion = [htmlOrder, canParseOrder, parseOrder, logs.splice(0)];

	const p = new URLSearchParams("a=1&a=undefined&a=null&a=");
	const has = new URLSearchParams("a=1").has("a", undefined);
	p.delete("a", undefined);
	const nulls = new URLSearchParams("a=1&a=null");
	nulls.delete("a", null);
	const linked = new URL("https://a.test/?a=1&a=undefined&b=2");
	linked.searchParams.delete("a", undefined);
	result.optionalValue = [has, p.toString(), nulls.toString(), linked.search];

	const s = new URLSearchParams();
	s.append("\uD800", "\uDC00");
	const record = new URLSearchParams({ "\uD800": "\uDC00" });
	const sequence = new URLSearchParams([["\uD800", "\uDC00"]]);
	const units = (value) =>
		value === null ? null : Array.from(value, (c) => c.charCodeAt(0));
	result.usv = [
		units(s.get("\uFFFD")),
		units(s.get("\uD800")),
		[...record].map((pair) => pair.map(units)),
		[...sequence].map((pair) => pair.map(units)),
	];
	const observed = [];
	for (const C of [ResizeObserver, IntersectionObserver]) {
		const o = new C(() => {});
		observed.push(
			attempt(() => o.unobserve()),
			attempt(() => o.unobserve(null)),
			attempt(() => o.unobserve({})),
		);
		o.unobserve(document.createElement("div"));
		o.disconnect();
	}
	observed.push(
		attempt(() => {
			new IntersectionObserver(() => {}, 1);
			return "accepted";
		}),
	);
	result.observers = observed;
	const matrix = {};
	for (const name of [
		"streamBeforeHTMLUnsafe",
		"streamAfterHTMLUnsafe",
		"streamReplaceWithHTMLUnsafe",
	]) {
		const host = document.createElement("div");
		host.innerHTML = "<i>seed</i><em>end</em>";
		const target = host.firstChild,
			w = target[name]().getWriter();
		const open = host.innerHTML;
		await w.write("<b>one</b>");
		const written = host.innerHTML;
		await w.close();
		matrix[name] = [open, written, host.innerHTML];
	}
	for (const comments of [true, false]) {
		const host = document.createElement("div");
		const w = host
			.streamAppendHTML({
				sanitizer: { replaceWithChildrenElements: ["div"], comments },
			})
			.getWriter();
		await w.write("<div><!--a--><b>one");
		await w.write("two</b></div>");
		await w.close();
		matrix["sanitize:" + comments] = host.innerHTML;
	}
	const script = document.createElement("script");
	script.textContent = "old";
	script.appendHTML("new");
	matrix.scriptSafe = script.textContent;
	matrix.urlNoBase = [
		URL.canParse("https://a.test/"),
		URL.parse("https://a.test/").href,
	];
	const detached = document.implementation.createHTMLDocument("");
	matrix.documentComment = attempt(() => {
		detached.documentElement.beforeHTMLUnsafe("<!--before-->");
		return "accepted";
	});
	matrix.documentParent = await (async () => {
		try {
			const w = detached.documentElement.streamBeforeHTMLUnsafe().getWriter();
			try {
				await w.write("<p>invalid</p>");
				await w.close();
				return ["accepted", detached.documentElement.localName];
			} catch (e) {
				return ["write", e.name, detached.documentElement.localName];
			}
		} catch (e) {
			return ["open", e.name, detached.documentElement.localName];
		}
	})();
	result.matrix = matrix;
	const originalWritable = globalThis.WritableStream;
	globalThis.WritableStream = function () {
		throw Error("guest constructor used");
	};
	try {
		result.reviewWritable = await (async () => {
			try {
				const h = document.createElement("div"),
					w = h.streamAppendHTMLUnsafe().getWriter();
				await w.write("<b>x</b>");
				await w.close();
				return h.innerHTML;
			} catch (e) {
				return e.name;
			}
		})();
	} finally {
		globalThis.WritableStream = originalWritable;
	}
	result.reviewScript = [];
	for (const name of [
		"streamHTML",
		"streamHTMLUnsafe",
		"streamAppendHTML",
		"streamAppendHTMLUnsafe",
		"streamPrependHTML",
		"streamPrependHTMLUnsafe",
	]) {
		const script = document.createElement("script");
		script.textContent = "old";
		result.reviewScript.push([
			attempt(() => {
				script[name]();
				return "accepted";
			}),
			script.textContent,
		]);
	}
	const th = document.createElement("div"),
		writerTemplate = th.streamAppendHTMLUnsafe().getWriter();
	await writerTemplate.write("<template><b>one");
	const parsedTemplate = th.firstChild,
		parsedContent = parsedTemplate.content,
		parsedB = parsedContent.firstChild;
	await writerTemplate.write("two</b><i>end</i></template>");
	await writerTemplate.close();
	result.reviewTemplate = [
		parsedTemplate.innerHTML,
		parsedContent === parsedTemplate.content,
		parsedB === parsedContent.firstChild,
		parsedContent.ownerDocument.defaultView === null,
	];
	const calls = [];
	customElements.define(
		"parity-review-one",
		class extends HTMLElement {
			constructor() {
				super();
				calls.push(["constructor", this.textContent]);
			}
			connectedCallback() {
				calls.push(["connected", this.textContent]);
			}
		},
	);
	const customHost = document.createElement("div");
	document.body.append(customHost);
	const customWriter = customHost.streamAppendHTMLUnsafe().getWriter();
	await customWriter.write("<parity-review-one>child</parity-review-one>");
	await customWriter.close();
	result.reviewCustom = calls;
	result.reviewOwnership = {};
	for (const change of [
		"keep",
		"replaceText",
		"removeText",
		"appendGuest",
		"moveOut",
	]) {
		const h = document.createElement("div"),
			w = h.streamAppendHTMLUnsafe().getWriter();
		await w.write("<template><b>one");
		const t = h.firstChild,
			b = t.content.firstChild;
		if (change === "replaceText") b.firstChild.data = "guest";
		if (change === "removeText") b.firstChild.remove();
		if (change === "appendGuest") b.append("guest");
		if (change === "moveOut") document.body.append(b);
		if (typeof globalThis.parityCollect === "function")
			globalThis.parityCollect();
		await w.write("two<i>end</i></b></template>");
		await w.close();
		result.reviewOwnership[change] = [
			t.innerHTML,
			b.innerHTML,
			b.ownerDocument === document,
		];
	}
	const adoptedHost = document.createElement("div"),
		adoptedWriter = adoptedHost.streamAppendHTMLUnsafe().getWriter();
	await adoptedWriter.write("<b>one");
	const adoptedB = adoptedHost.firstChild,
		frame = document.createElement("iframe");
	document.body.append(frame);
	frame.contentDocument.body.append(adoptedHost);
	if (typeof globalThis.parityCollect === "function")
		globalThis.parityCollect();
	await adoptedWriter.write("two<i>end</i></b>");
	await adoptedWriter.close();
	result.reviewOwnership.frame = [
		adoptedHost.innerHTML,
		adoptedB === adoptedHost.firstChild,
		adoptedB.ownerDocument === frame.contentDocument,
	];
	const recordHost = document.createElement("div"),
		recordWriter = recordHost.streamAppendHTMLUnsafe().getWriter();
	await recordWriter.write("<template>");
	const recordTemplate = recordHost.firstChild,
		mutationRows = [];
	const recorder = new MutationObserver((rows) => {
		for (const row of rows)
			mutationRows.push([
				row.type,
				row.target.nodeName,
				[...row.addedNodes].map((n) => n.nodeName),
				row.oldValue,
			]);
	});
	recorder.observe(recordTemplate.content, {
		subtree: true,
		childList: true,
		characterData: true,
		characterDataOldValue: true,
	});
	await recordWriter.write("<b>one<i>tw");
	await recordWriter.write("o</i></b></template>");
	await recordWriter.close();
	await Promise.resolve();
	recorder.disconnect();
	result.reviewRecords = [recordTemplate.innerHTML, mutationRows];
	const lifecycle = [];
	customElements.define(
		"parity-inert",
		class extends HTMLElement {
			constructor() {
				super();
				lifecycle.push(["constructor", this.textContent]);
			}
			connectedCallback() {
				lifecycle.push(["connected", this.textContent]);
			}
		},
	);
	const inertHost = document.createElement("div"),
		inertWriter = inertHost.streamAppendHTMLUnsafe().getWriter();
	await inertWriter.write(
		"<template><parity-inert>inner</parity-inert></template>",
	);
	await inertWriter.close();
	const beforeActivation = lifecycle.slice();
	document.body.append(inertHost.firstChild.content);
	result.reviewInertCustom = [beforeActivation, lifecycle];
	const reentry = [];
	customElements.define(
		"parity-reentrant",
		class extends HTMLElement {
			connectedCallback() {
				reentry.push(this.textContent);
				const i = document.createElement("i");
				i.textContent = "guest";
				this.append(i);
			}
		},
	);
	const reentryHost = document.createElement("div");
	document.body.append(reentryHost);
	const reentryWriter = reentryHost.streamAppendHTMLUnsafe().getWriter();
	await reentryWriter.write("<parity-reentrant>child</parity-reentrant>");
	await reentryWriter.close();
	result.reviewReentry = [reentry, reentryHost.firstChild.innerHTML];
	result.reviewStress = [];
	for (const [first, last, action] of [
		["<b><p>one", "two</b>three</p>", "plain"],
		["<template>", "<b><p>one</b>two</p></template>", "keep"],
		["<template><b><p>one", "two</b>three</p></template>", "clear"],
		[
			"<template><table>",
			"text<tr><td>x</td></tr></table></template>",
			"removeTable",
		],
	]) {
		const h = document.createElement("div"),
			w = h.streamAppendHTMLUnsafe().getWriter();
		await w.write(first);
		if (action !== "plain") {
			const content = h.firstChild.content;
			if (action === "clear") content.replaceChildren();
			if (action === "removeTable") content.firstChild.remove();
		}
		await w.write(last);
		await w.close();
		result.reviewStress.push(h.innerHTML);
	}
	for (const [first, last] of [
		["<template><template><b>one", "two</b>three</template></template>"],
		["<template><table><b>one", "two</b>three</table></template>"],
		["<template><b><i>one", "two</b>three</i></template>"],
		["<template><b><p>one", "two</b>three</p></template>"],
		["<template><b><p><i>one", "</b>two</i>three</p></template>"],
		[
			"<template><table><tbody><tr><td>one",
			"</td></tr>two</tbody></table></template>",
		],
		["<template><table>", "text<tr><td>x</td></tr></table></template>"],
		["<template><div><template>", "<i>x</i></template></div></template>"],
	]) {
		const h = document.createElement("div"),
			w = h.streamAppendHTMLUnsafe().getWriter();
		await w.write(first);
		h.firstChild.content;
		await w.write(last);
		await w.close();
		result.reviewStress.push(h.innerHTML);
	}
	for (const action of ["keep", "remove", "otherDocument"]) {
		const h = document.createElement("div");
		h.innerHTML = "<i>end</i>";
		const anchor = h.firstChild,
			w = anchor.streamBeforeHTMLUnsafe().getWriter();
		await w.write("<table>");
		const frame = document.createElement("iframe");
		document.body.append(frame);
		frame.contentDocument.body.append(h);
		if (action === "remove") anchor.remove();
		if (action === "otherDocument") document.body.append(anchor);
		let error = null;
		try {
			await w.write("text<tr><td>x</td></tr></table>");
			await w.close();
		} catch (e) {
			error = e.name;
		}
		result.reviewStress.push([h.innerHTML, error]);
	}
	const closeHost = document.createElement("div");
	document.body.append(closeHost);
	const closeWriter = closeHost.streamAppendHTMLUnsafe().getWriter();
	await closeWriter.write("<parity-review-one");
	await closeWriter.close();
	result.reviewStress.push(closeHost.innerHTML);
	const dropped = document.createElement("div"),
		droppedWriter = dropped
			.streamAppendHTML({ sanitizer: { removeElements: ["template"] } })
			.getWriter();
	await droppedWriter.write("<template><b>hidden</b></template><i>shown</i>");
	await droppedWriter.close();
	result.reviewStress.push(dropped.innerHTML);
	result.reviewTwo = await (async () => {
		const r = {},
			attempt = (f) => {
				try {
					return f();
				} catch (e) {
					return e.name;
				}
			};
		r.thresholds = [];
		for (const v of [
			new Set([0.8, 0.2, 0.2]),
			{
				*[Symbol.iterator]() {
					yield 0.6;
					yield 0.1;
				},
			},
			[0.3, 0.3],
			1n,
		])
			r.thresholds.push(
				attempt(() =>
					Array.from(
						new IntersectionObserver(() => {}, { threshold: v }).thresholds,
					),
				),
			);
		const a = [0.1];
		a[Symbol.iterator] = function* () {
			yield 0.7;
		};
		r.thresholdIterator = attempt(() =>
			Array.from(
				new IntersectionObserver(() => {}, { threshold: a }).thresholds,
			),
		);
		function f() {}
		f.a = "b";
		r.callableRecord = new URLSearchParams(f).toString();
		const log = [];
		r.tupleOrder = attempt(() =>
			new URLSearchParams([
				[
					{
						toString() {
							log.push("convert");
							return "a";
						},
					},
					"b",
					"c",
				],
			]).toString(),
		);
		r.tupleLog = log;
		r.invalidPair = attempt(() => new URLSearchParams([null]).toString());
		function pair() {}
		pair[Symbol.iterator] = function* () {
			yield "a";
			yield "b";
		};
		r.callablePair = attempt(() => new URLSearchParams([pair]).toString());
		r.encoder = [];
		const enc = new TextEncoder();
		for (const x of [
			new Uint8Array(4),
			new Uint8ClampedArray(4),
			Object.create(Uint8Array.prototype),
			new Proxy(new Uint8Array(4), {}),
			new Uint8Array(0),
		])
			r.encoder.push(attempt(() => enc.encodeInto("ab", x)));
		const x = new Uint8Array(4);
		Object.setPrototypeOf(x, null);
		r.encoderNoProto = attempt(() => enc.encodeInto("ab", x));
		const fake = new Uint16Array(4);
		Object.setPrototypeOf(fake, Uint8Array.prototype);
		r.encoderFake = attempt(() => enc.encodeInto("ab", fake));
		const frame = document.createElement("iframe");
		document.body.append(frame);
		r.encoderOtherRealm = attempt(() =>
			enc.encodeInto("ab", new frame.contentWindow.Uint8Array(4)),
		);
		return r;
	})();
	result.docSweep = await (async () => {
		const r = {},
			p = Document.prototype,
			d = Object.getOwnPropertyDescriptor(p, "oninstallresult");
		r.documentHandler = d
			? {
					enumerable: d.enumerable,
					configurable: d.configurable,
					get: [
						d.get.name,
						d.get.length,
						Function.prototype.toString.call(d.get),
					],
					set: [
						d.set.name,
						d.set.length,
						Function.prototype.toString.call(d.set),
					],
				}
			: null;
		r.fragmentQuery = [
			DocumentFragment.prototype.querySelector.name,
			DocumentFragment.prototype.querySelector.length,
			Function.prototype.toString.call(
				DocumentFragment.prototype.querySelector,
			),
		];
		let calls = [];
		document.oninstallresult = function (e) {
			calls.push([this === document, e.type]);
			return false;
		};
		const e = new Event("installresult", { cancelable: true });
		r.dispatch = [document.dispatchEvent(e), e.defaultPrevented, calls];
		document.oninstallresult = null;
		r.default = document.oninstallresult;
		return r;
	})();
	result.deepScan = {};
	const deepAttempt = (fn) => {
		try {
			return fn();
		} catch (e) {
			return e.name;
		}
	};
	result.deepScan.thresholds = [
		null,
		{},
		[],
		new Set(),
		{ [Symbol.iterator]: null },
		{ [Symbol.iterator]: 1 },
		NaN,
		Infinity,
		-1,
		2,
		1 + Number.EPSILON,
		-Number.MIN_VALUE,
	].map((threshold) =>
		deepAttempt(() => [
			...new IntersectionObserver(() => {}, { threshold }).thresholds,
		]),
	);
	result.deepScan.contexts = [];
	for (const [ns, tag, html] of [
		[null, "table", "<tr><td>one"],
		[null, "select", "<option>one"],
		["http://www.w3.org/2000/svg", "svg", "<g><text>one"],
		["http://www.w3.org/1998/Math/MathML", "math", "<mi>one"],
	]) {
		const host = ns
				? document.createElementNS(ns, tag)
				: document.createElement(tag),
			writer = host.streamAppendHTMLUnsafe().getWriter();
		await writer.write(html);
		await writer.write("two");
		await writer.close();
		result.deepScan.contexts.push([
			host.innerHTML,
			host.firstChild.namespaceURI,
		]);
	}
	return JSON.stringify(result);
})();
