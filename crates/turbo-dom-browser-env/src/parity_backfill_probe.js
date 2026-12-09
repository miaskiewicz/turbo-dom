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

	const fnMeta = (fn) => {
		let constructible = false;
		try {
			Reflect.construct(function () {}, [], fn);
			constructible = true;
		} catch {}
		return [
			fn.name,
			fn.length,
			Function.prototype.toString.call(fn),
			constructible,
		];
	};
	const cdataDoc = document.implementation.createDocument(null, "root");
	const cdata = cdataDoc.createCDATASection("text");
	const svgRoot = document.createElementNS("http://www.w3.org/2000/svg", "svg");
	result.deepMetadata = {
		urlIteratorEnumerable: Object.getOwnPropertyDescriptor(
			URLSearchParams.prototype,
			Symbol.iterator,
		).enumerable,
		cdata: [
			Object.getPrototypeOf(CDATASection).name,
			Object.getPrototypeOf(CDATASection.prototype).constructor.name,
			cdata instanceof Text,
			cdata.wholeText,
		],
		svg: [
			Object.getPrototypeOf(SVGSVGElement).name,
			Object.getPrototypeOf(SVGSVGElement.prototype).constructor.name,
			svgRoot instanceof SVGGraphicsElement,
		],
		pathMethods: Object.fromEntries(
			Object.getOwnPropertyNames(Path2D.prototype)
				.filter((name) => name !== "constructor")
				.map((name) => [name, fnMeta(Path2D.prototype[name])]),
		),
		canvasDataURLLength: HTMLCanvasElement.prototype.toDataURL.length,
		unscopables: Object.fromEntries(
			[Document, DocumentFragment, Element, CharacterData, DocumentType].map(
				(C) => [C.name, Object.keys(C.prototype[Symbol.unscopables])],
			),
		),
	};
	result.characterHTML = {};
	for (const kind of ["text", "comment", "cdata", "instruction"]) {
		const record = {};
		for (const prefix of ["", "stream"])
			for (const position of ["Before", "After", "ReplaceWith"])
				for (const unsafe of [false, true]) {
					const name =
						(prefix ? prefix + position : position.toLowerCase() + "").replace(
							/^replacewith$/,
							"replaceWith",
						) +
						"HTML" +
						(unsafe ? "Unsafe" : "");
					const xml = kind === "cdata" || kind === "instruction";
					const doc = xml
						? document.implementation.createDocument(null, "root")
						: document;
					const h = xml ? doc.documentElement : doc.createElement("div");
					const node =
						kind === "text"
							? doc.createTextNode("seed")
							: kind === "comment"
								? doc.createComment("seed")
								: kind === "cdata"
									? doc.createCDATASection("seed")
									: doc.createProcessingInstruction("target", "seed");
					h.append(node);
					if (typeof node[name] !== "function") {
						record[name] = "missing";
						continue;
					}
					if (prefix) {
						const w = node[name]().getWriter();
						await w.write("<b>one");
						const first = h.innerHTML;
						await w.write("two</b><script>1</script>");
						await w.close();
						record[name] = [first, h.innerHTML];
					} else {
						node[name]("<b>one</b><script>1</script>");
						record[name] = h.innerHTML;
					}
				}
		result.characterHTML[kind] = record;
	}

	result.characterEdges = [];
	for (const name of [
		"beforeHTML",
		"afterHTMLUnsafe",
		"replaceWithHTML",
		"streamBeforeHTML",
		"streamAfterHTMLUnsafe",
		"streamReplaceWithHTML",
	]) {
		const detached = document.createTextNode("seed");
		const run = (fn) => {
			try {
				fn();
				return "accepted";
			} catch (e) {
				return [e.name, e.message];
			}
		};
		result.characterEdges.push([
			name,
			run(() =>
				CharacterData.prototype[name].call(document.createElement("i"), "x"),
			),
			run(() => detached[name]()),
		]);
	}
	const d = document.implementation.createHTMLDocument(""),
		comment = d.createComment("x");
	d.append(comment);
	result.characterEdges.push([
		attempt(() => comment.beforeHTMLUnsafe("x")),
		attempt(() => comment.streamBeforeHTMLUnsafe()),
	]);
	const sh = document.createElement("div").attachShadow({ mode: "open" }),
		st = document.createTextNode("seed");
	sh.append(st);
	st.beforeHTML("<b>one</b>");
	result.characterEdges.push(sh.innerHTML);

	result.tableAPI = await (async () => {
		const table = document.createElement("table");
		if (typeof table.insertRow !== "function") return "missing";
		const r = {},
			names = [
				"HTMLTableElement",
				"HTMLTableCaptionElement",
				"HTMLTableSectionElement",
				"HTMLTableRowElement",
				"HTMLTableCellElement",
				"HTMLTableColElement",
			];
		r.shapes = Object.fromEntries(
			names.map((name) => [
				name,
				Object.fromEntries(
					Object.getOwnPropertyNames(globalThis[name].prototype)
						.filter((k) => k !== "constructor")
						.map((k) => {
							const d = Object.getOwnPropertyDescriptor(
								globalThis[name].prototype,
								k,
							);
							return [
								k,
								d.value
									? fnMeta(d.value)
									: [
											d.enumerable,
											d.configurable,
											fnMeta(d.get),
											d.set ? fnMeta(d.set) : null,
										],
							];
						}),
				),
			]),
		);
		const snapshot = (t) => [
			t.innerHTML,
			[...t.rows].map((row) => [
				row.id,
				row.rowIndex,
				row.sectionRowIndex,
				[...row.cells].map((cell) => [cell.localName, cell.cellIndex]),
			]),
		];
		r.empty = [
			table.rows.length,
			table.tBodies.length,
			table.caption,
			table.tHead,
			table.tFoot,
			table.rows === table.rows,
			table.tBodies === table.tBodies,
			Object.prototype.toString.call(table.rows),
		];
		const cap = table.createCaption();
		cap.id = "caption";
		const head = table.createTHead(),
			foot = table.createTFoot(),
			body = table.createTBody();
		head.insertRow().id = "head";
		body.insertRow().id = "body";
		foot.insertRow().id = "foot";
		r.creators = [
			table.createCaption() === cap,
			table.createTHead() === head,
			table.createTFoot() === foot,
			table.createTBody() !== body,
		];
		const rows = table.rows,
			bodies = table.tBodies;
		table.insertRow(1).id = "middle";
		table.insertRow().id = "last";
		r.order = snapshot(table);
		const row = rows[1],
			cells = row.cells;
		const c = row.insertCell();
		c.id = "cell";
		row.insertCell(0);
		row.append(document.createElement("th"));
		r.cells = [
			cells === row.cells,
			cells.length,
			cells.namedItem("cell") === c,
			c.cellIndex,
		];
		row.deleteCell(0);
		row.deleteCell(-1);
		r.cellAfter = [cells.length, c.cellIndex];
		table.deleteRow(0);
		table.deleteRow(-1);
		r.live = [rows.length, bodies.length, snapshot(table)];
		table.deleteCaption();
		table.deleteTHead();
		table.deleteTFoot();
		r.deleted = [table.caption, table.tHead, table.tFoot, snapshot(table)];
		r.errors = [];
		for (const [object, name] of [
			[table, "insertRow"],
			[table, "deleteRow"],
			[body, "insertRow"],
			[body, "deleteRow"],
			[row, "insertCell"],
			[row, "deleteCell"],
		])
			for (const index of [-2, 999, Symbol(), 1n])
				r.errors.push([
					name,
					attempt(() => {
						object[name](index);
						return "accepted";
					}),
				]);
		r.emptyDelete = [];
		for (const [tag, name] of [
			["table", "deleteRow"],
			["tbody", "deleteRow"],
			["tr", "deleteCell"],
		]) {
			const e = document.createElement(tag);
			r.emptyDelete.push([
				attempt(() => {
					e[name](-1);
					return "accepted";
				}),
				attempt(() => {
					e[name]();
					return "accepted";
				}),
				attempt(() => {
					e[name](0);
					return "accepted";
				}),
			]);
		}
		r.indices = [];
		for (const index of [
			undefined,
			null,
			NaN,
			Infinity,
			4294967296,
			4294967295,
		]) {
			const t = document.createElement("table");
			t.createTBody();
			r.indices.push(
				attempt(() => {
					t.insertRow(index);
					return [t.rows.length, t.rows[0].rowIndex, t.rows[0].sectionRowIndex];
				}),
			);
		}
		const loose = document.createElement("tr");
		loose.id = "loose";
		const holder = document.createElement("div");
		holder.append(loose);
		r.orphans = [
			loose.rowIndex,
			loose.sectionRowIndex,
			document.createElement("td").cellIndex,
		];
		const direct = document.createElement("table");
		direct.append(document.createElement("tfoot"));
		direct.firstChild.append(document.createElement("tr"));
		direct.append(loose);
		r.direct = snapshot(direct);
		const nested = document.createElement("table");
		nested.innerHTML =
			"<thead><tr id=h></tr></thead><tbody><tr id=a><td><table><tbody><tr id=nested></tr></tbody></table></td></tr></tbody><tfoot><tr id=f></tr></tfoot>";
		r.nested = [...nested.rows].map((x) => x.id);
		r.setters = [];
		for (const key of ["caption", "tHead", "tFoot"]) {
			const t = document.createElement("table");
			for (const tag of [
				"div",
				key === "caption" ? "caption" : key === "tHead" ? "thead" : "tfoot",
			])
				r.setters.push([
					key,
					tag,
					attempt(() => {
						t[key] = document.createElement(tag);
						return t[key]?.localName;
					}),
				]);
			t[key] = null;
			r.setters.push([
				key,
				t[key],
				attempt(() => {
					t[key] = {};
					return "accepted";
				}),
			]);
		}
		r.reflections = [];
		for (const [tag, props] of [
			[
				"table",
				[
					"align",
					"border",
					"frame",
					"rules",
					"summary",
					"width",
					"bgColor",
					"cellPadding",
					"cellSpacing",
				],
			],
			["tbody", ["align", "ch", "chOff", "vAlign"]],
			["tr", ["align", "ch", "chOff", "vAlign", "bgColor"]],
			[
				"td",
				[
					"align",
					"axis",
					"height",
					"width",
					"ch",
					"chOff",
					"vAlign",
					"abbr",
					"scope",
					"headers",
				],
			],
			["col", ["align", "ch", "chOff", "vAlign", "width"]],
		])
			for (const prop of props) {
				const e = document.createElement(tag);
				const initial = e[prop];
				e[prop] = null;
				r.reflections.push([
					tag,
					prop,
					initial,
					e[prop],
					e.getAttributeNames().map((k) => [k, e.getAttribute(k)]),
				]);
			}
		r.spans = [];
		for (const [tag, prop] of [
			["td", "colSpan"],
			["td", "rowSpan"],
			["col", "span"],
		])
			for (const value of [
				null,
				0,
				1,
				-1,
				1001,
				70000,
				NaN,
				Infinity,
				"2.9",
				4294967296,
			]) {
				const e = document.createElement(tag);
				e[prop] = value;
				r.spans.push([
					tag,
					prop,
					String(value),
					e[prop],
					e.getAttribute(prop.toLowerCase()),
				]);
			}
		const nowrap = document.createElement("td");
		nowrap.noWrap = true;
		r.noWrap = [nowrap.noWrap, nowrap.getAttribute("nowrap")];
		nowrap.noWrap = false;
		r.noWrap.push(nowrap.noWrap, nowrap.hasAttribute("nowrap"));
		r.brands = [];
		for (const [C, prop] of [
			[HTMLTableElement, "rows"],
			[HTMLTableSectionElement, "rows"],
			[HTMLTableRowElement, "cells"],
			[HTMLTableCellElement, "cellIndex"],
			[HTMLTableColElement, "span"],
		])
			r.brands.push(
				attempt(() =>
					Object.getOwnPropertyDescriptor(C.prototype, prop).get.call(
						document.createElement("div"),
					),
				),
			);

		r.rawSpans = [];
		for (const prop of ["colSpan", "rowSpan"])
			for (const value of [
				null,
				"",
				"bad",
				" -1",
				" +2tail",
				"0",
				"2147483648",
				"4294967296",
				"999999999999999999999999999999",
			]) {
				const e = document.createElement("td");
				if (value !== null) e.setAttribute(prop.toLowerCase(), value);
				r.rawSpans.push([prop, value, e[prop]]);
			}
		r.more = [];
		for (const html of [
			"",
			"<!--x-->text<caption></caption><colgroup></colgroup><tbody></tbody>",
			"<tbody id=one></tbody><tfoot></tfoot><tbody id=two></tbody>",
		]) {
			const t = document.createElement("table");
			t.innerHTML = html;
			const b = t.createTBody();
			t.createTHead();
			t.createCaption();
			t.createTFoot();
			r.more.push(t.innerHTML);
			t.tHead = t.tHead;
			t.caption = t.caption;
			t.tFoot = t.tFoot;
			r.more.push(t.innerHTML);
			t.deleteCaption();
			t.deleteCaption();
			t.deleteTHead();
			t.deleteTHead();
			t.deleteTFoot();
			t.deleteTFoot();
			r.more.push(t.innerHTML);
		}
		const bare = document.createElement("table");
		bare.insertRow();
		bare.insertRow(1);
		bare.insertRow(0);
		bare.rows[0].insertCell(0);
		bare.rows[0].insertCell(0);
		bare.rows[0].deleteCell(0);
		bare.deleteRow(0);
		r.more.push(snapshot(bare));
		const section = document.createElement("tbody");
		section.insertRow();
		section.insertRow(0);
		section.deleteRow(0);
		r.more.push(section.innerHTML);
		const foreign = document.createElementNS(
			"http://www.w3.org/2000/svg",
			"tr",
		);
		bare.append(
			"text",
			document.createComment("x"),
			foreign,
			document.createElement("colgroup"),
		);
		r.more.push(bare.rows.length);
		const freeRow = document.createElement("tr");
		r.more.push([freeRow.rowIndex, freeRow.sectionRowIndex]);
		const headerCell = document.createElement("th");
		freeRow.append(headerCell);
		r.more.push(headerCell.cellIndex);
		const frame = document.createElement("iframe");
		document.body.append(frame);
		const beforeAdopt = bare.rows;
		frame.contentDocument.body.append(bare);
		bare.insertRow();
		r.more.push([
			beforeAdopt === bare.rows,
			beforeAdopt.length,
			bare.rows[0].ownerDocument === frame.contentDocument,
		]);
		r.setterErrors = [];
		for (const [C, tag, prop] of [
			[HTMLTableElement, "table", "caption"],
			[HTMLTableElement, "table", "align"],
			[HTMLTableCellElement, "td", "colSpan"],
			[HTMLTableCellElement, "td", "scope"],
		]) {
			const e = document.createElement(tag),
				setter = Object.getOwnPropertyDescriptor(C.prototype, prop).set;
			r.setterErrors.push([
				attempt(() => {
					setter.call(e);
					return "accepted";
				}),
				attempt(() => {
					setter.call(e, Symbol());
					return "accepted";
				}),
			]);
		}
		const sc = document.createElement("th");
		r.scopes = [];
		for (const value of ["ROW", "col", "rowgroup", "colgroup", "bad"]) {
			sc.scope = value;
			r.scopes.push(sc.scope);
		}
		const clean = document.createElement("table");
		clean.tHead = null;
		clean.caption = undefined;
		clean.tFoot = undefined;
		r.more.push(clean.innerHTML);
		r.deleteConversion = [];
		for (const [tag, method, html] of [
			["table", "deleteRow", "<tbody><tr id=a></tr><tr id=b></tr></tbody>"],
			["tbody", "deleteRow", "<tr id=a></tr><tr id=b></tr>"],
			["tr", "deleteCell", "<td id=a></td><td id=b></td>"],
		]) {
			const e = document.createElement(tag);
			e.innerHTML = html;
			e[method]({
				valueOf() {
					e[method](0);
					return 0;
				},
			});
			r.deleteConversion.push(e.innerHTML);
		}
		r.setterNoArgs = {};
		for (const [C, tag] of [
			[HTMLTableElement, "table"],
			[HTMLTableSectionElement, "tbody"],
			[HTMLTableRowElement, "tr"],
			[HTMLTableCellElement, "td"],
			[HTMLTableColElement, "col"],
		]) {
			r.setterNoArgs[C.name] = {};
			for (const key of Object.getOwnPropertyNames(C.prototype)) {
				const d = Object.getOwnPropertyDescriptor(C.prototype, key);
				if (d.set) {
					const e = document.createElement(tag);
					r.setterNoArgs[C.name][key] = attempt(() => {
						d.set.call(e);
						return e[key];
					});
				}
			}
		}
		const oldIterator = Array.prototype[Symbol.iterator],
			oldCreate = Object.create;
		try {
			Array.prototype[Symbol.iterator] = function () {
				throw Error("guest iterator");
			};
			Object.create = function () {
				throw Error("guest create");
			};
			r.poison = [bare.rows.length, bare.caption, bare.tBodies.length];
		} catch (e) {
			r.poison = e.name;
		} finally {
			Array.prototype[Symbol.iterator] = oldIterator;
			Object.create = oldCreate;
		}
		return r;
	})();

	result.xmlScripts = [];
	for (const doc of [
		document.implementation.createHTMLDocument(""),
		document.implementation.createDocument(null, "root"),
		new DOMParser().parseFromString(
			'<html xmlns="http://www.w3.org/1999/xhtml"><body/></html>',
			"application/xhtml+xml",
		),
	]) {
		const host = doc.body || doc.documentElement,
			html =
				"<b>x</b><script>1</script><svg><script>2</script></svg><math><script>3</script></math>";
		host.setHTMLUnsafe(html);
		const namespaces = () => [
			host.children[0].namespaceURI,
			host.children[1].namespaceURI,
			host.children[2].firstChild.namespaceURI,
			host.children[3].firstChild.namespaceURI,
			doc.createElementNS("http://www.w3.org/1999/xhtml", "script")
				.namespaceURI,
		];
		const sync = namespaces();
		host.replaceChildren();
		const writer = host.streamAppendHTMLUnsafe().getWriter();
		await writer.write(html);
		await writer.close();
		result.xmlScripts.push([sync, namespaces()]);
	}

	const attrDoc = document.implementation.createDocument(null, "root"),
		attrHost = attrDoc.documentElement;
	const attrHTML =
		'<script xmlns="urn:decl" xml:lang="en" xlink:href="u"></script>';
	const attrRecords = () =>
		[...attrHost.firstChild.attributes].map((a) => [
			a.name,
			a.localName,
			a.namespaceURI,
			a.prefix,
			a.value,
		]);
	attrHost.setHTMLUnsafe(attrHTML);
	result.xmlScriptAttributes = [attrRecords()];
	attrHost.replaceChildren();
	const attrWriter = attrHost.streamAppendHTMLUnsafe().getWriter();
	await attrWriter.write(attrHTML);
	await attrWriter.close();
	result.xmlScriptAttributes.push(attrRecords());
	result.legacyElements = (() => {
		const r = { shapes: {}, values: {}, start: [], attributes: [] };
		const reflectionDoc = document.implementation.createHTMLDocument(""),
			base = reflectionDoc.createElement("base");
		base.href = "https://parity.invalid/root/";
		reflectionDoc.head.append(base);
		for (const [owner, tag, names] of [
			["HTMLHRElement", "hr", ["align", "color", "noShade", "size", "width"]],
			["HTMLOListElement", "ol", ["reversed", "start", "type", "compact"]],
			["HTMLUListElement", "ul", ["compact", "type"]],
			["HTMLDListElement", "dl", ["compact"]],
			["HTMLMenuElement", "menu", ["compact"]],
			["HTMLTitleElement", "title", ["text"]],
			["HTMLTimeElement", "time", ["dateTime"]],
			["HTMLQuoteElement", "q", ["cite"]],
			["HTMLPreElement", "pre", ["width"]],
			["HTMLParagraphElement", "p", ["align"]],
			["HTMLLIElement", "li", ["value", "type"]],
			["HTMLHeadingElement", "h2", ["align"]],
			["HTMLDataElement", "data", ["value"]],
			["HTMLBRElement", "br", ["clear"]],
		]) {
			for (const name of names) {
				const d = Object.getOwnPropertyDescriptor(
					globalThis[owner].prototype,
					name,
				);
				const e = reflectionDoc.createElement(tag),
					key = owner + "." + name;
				r.shapes[key] = d
					? [
							d.enumerable,
							d.configurable,
							d.get.name,
							d.get.length,
							d.set.name,
							d.set.length,
							attempt(() => d.get.call({})),
							attempt(() => d.set.call({}, 1)),
							attempt(() => d.set.call(e)),
						]
					: null;
				r.values[key] = [reflectionDoc.createElement(tag)[name]];
				for (const value of [
					"",
					"UPPER",
					null,
					undefined,
					false,
					0,
					true,
					Symbol("s"),
					1n,
				]) {
					e.removeAttribute(name.toLowerCase());
					r.values[key].push([
						attempt(() => {
							e[name] = value;
							return typeof e[name] === "bigint"
								? ["BigInt", String(e[name])]
								: e[name];
						}),
						e.getAttribute(name.toLowerCase()),
					]);
				}
				e.setAttribute(name.toLowerCase(), "raw");
				r.values[key].push(
					typeof e[name] === "bigint" ? ["BigInt", String(e[name])] : e[name],
				);
			}
		}
		const ol = document.createElement("ol");
		for (const value of [
			0,
			-0,
			-1,
			1.75,
			-1.75,
			-2147483648,
			2147483647,
			2147483648,
			-2147483649,
			4294967297,
			NaN,
			Infinity,
			-Infinity,
			"12px",
			[],
			{
				valueOf() {
					return -4;
				},
			},
			{
				valueOf() {
					throw new RangeError("coerce");
				},
			},
		]) {
			r.start.push([
				attempt(() => {
					ol.start = value;
					return ol.start;
				}),
				ol.getAttribute("start"),
			]);
		}
		for (const raw of [
			"",
			" ",
			"12px",
			" +12more",
			" -12more",
			"--1",
			"+-1",
			"0x10",
			"-0",
			"2147483647",
			"2147483648",
			"-2147483648",
			"-2147483649",
			"999999999999999999999999999",
			"\t\n\f\r 7",
		]) {
			ol.setAttribute("start", raw);
			r.attributes.push([ol.start, Object.is(ol.start, -0)]);
		}
		const moreValues = [
			"",
			" -12more",
			" +12more",
			"2147483648",
			"4294967295",
			"4294967296",
			"-2147483648",
			"-2147483649",
			"-0",
		];
		r.moreNumbers = {};
		for (const [tag, name] of [
			["li", "value"],
			["pre", "width"],
		]) {
			const e = reflectionDoc.createElement(tag),
				rows = [];
			for (const raw of moreValues) {
				e.setAttribute(name, raw);
				rows.push([e[name], Object.is(e[name], -0)]);
			}
			for (const value of [
				-1,
				-2147483649,
				4294967297,
				1.75,
				NaN,
				Infinity,
				Symbol("s"),
				1n,
			]) {
				rows.push([
					attempt(() => {
						e[name] = value;
						return typeof e[name] === "bigint"
							? ["BigInt", String(e[name])]
							: e[name];
					}),
					e.getAttribute(name),
				]);
			}
			r.moreNumbers[tag + "." + name] = rows;
		}
		const title = document.createElement("title"),
			span = document.createElement("span");
		span.textContent = "nested";
		title.append("left", span, document.createComment("skip"), "right");
		r.title = [title.text, title.textContent];
		title.text = null;
		r.title.push(title.text, title.textContent, title.childNodes.length);
		const xmlDoc = document.implementation.createDocument(
				"http://www.w3.org/1999/xhtml",
				"html",
			),
			xmlTitle = xmlDoc.createElementNS(
				"http://www.w3.org/1999/xhtml",
				"title",
			);
		xmlTitle.append(
			xmlDoc.createCDATASection("cdata"),
			xmlDoc.createTextNode("text"),
			xmlDoc.createProcessingInstruction("skip", "pi"),
		);
		r.xmlTitle = xmlTitle.text;
		const map = document.createElement("map"),
			a = document.createElement("area"),
			nested = document.createElement("div");
		const areas = map.areas;
		const d = Object.getOwnPropertyDescriptor(
			HTMLMapElement.prototype,
			"areas",
		);
		r.map = d
			? [
					d.enumerable,
					d.configurable,
					d.get.name,
					d.get.length,
					!!d.set,
					attempt(() => d.get.call({})),
					attempt(() => d.get.call(document.createElement("div"))),
				]
			: null;
		if (areas) {
			r.map.push(
				areas === map.areas,
				Object.prototype.toString.call(areas),
				areas.length,
			);
			a.id = "first";
			nested.append(a);
			map.append(nested);
			map.append(document.createElementNS("urn:foreign", "area"));
			r.map.push(areas.length, areas[0] === a, areas.namedItem("first") === a);
			a.id = "next";
			r.map.push(
				areas.namedItem("first") === null,
				areas.namedItem("next") === a,
			);
			a.remove();
			r.map.push(areas.length);
			const other = document.implementation.createHTMLDocument("");
			other.adoptNode(map);
			map.append(a);
			r.map.push(areas === map.areas, areas.length, areas[0] === a);
		}
		r.unsigned = {};
		for (const [tag, name] of [
			["video", "width"],
			["video", "height"],
			["img", "hspace"],
			["img", "vspace"],
			["object", "hspace"],
			["object", "vspace"],
		]) {
			const e = document.createElement(tag),
				rows = [];
			for (const value of [
				NaN,
				Infinity,
				-Infinity,
				1.25,
				-1,
				2147483648,
				4294967297,
				1n,
				Symbol("s"),
				{
					valueOf() {
						throw new RangeError("coerce");
					},
				},
			]) {
				rows.push([
					attempt(() => {
						e[name] = value;
						return e[name];
					}),
					e.getAttribute(name),
				]);
			}
			r.unsigned[tag + "." + name] = rows;
		}
		return r;
	})();
	return JSON.stringify(result);
})();
