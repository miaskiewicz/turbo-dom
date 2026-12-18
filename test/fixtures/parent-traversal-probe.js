(function (w) {
	const d = w.document,
		out = {},
		fail = (fn) => {
			try {
				fn();
				return null;
			} catch (e) {
				return e.name;
			}
		};
	const names = (list) => Array.from(list, (node) => node.localName);
	const xml = d.implementation.createDocument(null, "root"),
		list = xml.children;
	const snapshot = () => [
		names(list),
		xml.firstElementChild?.localName ?? null,
		xml.lastElementChild?.localName ?? null,
		xml.childElementCount,
		list === xml.children,
	];
	out.document = [snapshot()];
	xml.insertBefore(xml.createComment("before"), xml.documentElement);
	xml.append(xml.createComment("after"));
	out.document.push(snapshot());
	xml.documentElement.remove();
	out.document.push(snapshot());
	const replacement = xml.createElementNS("urn:test", "n:Replacement");
	replacement.setAttribute("id", "pick");
	xml.append(replacement);
	out.document.push(snapshot());
	out.collection = [
		list instanceof w.HTMLCollection,
		Object.getPrototypeOf(list) === w.HTMLCollection.prototype,
		list.namedItem("pick") === replacement,
		list.item(0) === replacement,
		list.item(1),
		list[1] === undefined,
		Object.prototype.toString.call(list),
	];
	xml.replaceChildren();
	xml.append(xml.createComment("replace"), xml.createElement("holder"));
	out.document.push(snapshot());
	const parent = xml.documentElement,
		lead = xml.createComment("lead"),
		text = xml.createTextNode("text"),
		a = xml.createElement("a"),
		pi = xml.createProcessingInstruction("target", "data"),
		cdata = xml.createCDATASection("cdata"),
		middle = xml.createComment("middle"),
		b = xml.createElement("b"),
		tail = xml.createTextNode("tail");
	parent.append(lead, text, a, pi, cdata, middle, b, tail);
	const siblings = (node) => [
		node.previousElementSibling?.localName ?? null,
		node.nextElementSibling?.localName ?? null,
	];
	out.siblings = [lead, text, pi, cdata, middle, tail].map(siblings);
	a.remove();
	out.mutations = [siblings(pi)];
	const c = xml.createElement("c");
	parent.insertBefore(c, b);
	out.mutations.push(siblings(pi));
	parent.insertBefore(b, lead);
	out.mutations.push(siblings(lead));
	lead.remove();
	out.mutations.push(siblings(lead));
	const fragment = xml.createDocumentFragment(),
		fragmentText = xml.createTextNode("f"),
		fragmentElement = xml.createElement("fragment");
	fragment.append(fragmentText, fragmentElement);
	out.fragment = siblings(fragmentText);
	const host = d.createElement("div"),
		shadow = host.attachShadow({ mode: "closed" }),
		shadowText = d.createTextNode("s"),
		shadowElement = d.createElement("inside"),
		shadowTail = d.createComment("tail");
	shadow.append(shadowText, shadowElement, shadowTail);
	out.shadow = [siblings(shadowText), siblings(shadowTail)];
	const documentNames = [
			"children",
			"firstElementChild",
			"lastElementChild",
			"childElementCount",
		],
		characterNames = ["previousElementSibling", "nextElementSibling"];
	const descriptor = (prototype, name) => {
		const desc = Object.getOwnPropertyDescriptor(prototype, name);
		return [
			name,
			typeof desc.get,
			typeof desc.set,
			desc.enumerable,
			desc.configurable,
		];
	};
	out.descriptors = [
		documentNames.map((name) => descriptor(w.Document.prototype, name)),
		characterNames.map((name) => descriptor(w.CharacterData.prototype, name)),
	];
	const fake = new Proxy(
		{},
		{
			get() {
				throw Error("guest get");
			},
			getPrototypeOf() {
				throw Error("guest prototype");
			},
		},
	);
	out.brands = documentNames.map((name) => {
		const get = Object.getOwnPropertyDescriptor(w.Document.prototype, name).get;
		return [
			fail(() => get.call(fake)),
			fail(() => get.call(parent)),
			fail(() => get.call(null)),
		];
	});
	out.brands.push(
		...characterNames.map((name) => {
			const get = Object.getOwnPropertyDescriptor(
				w.CharacterData.prototype,
				name,
			).get;
			return [
				fail(() => get.call(fake)),
				fail(() => get.call(parent)),
				fail(() => get.call(null)),
			];
		}),
	);
	let calls = 0;
	Object.defineProperty(text, "nodeType", {
		get() {
			calls++;
			throw Error("nodeType");
		},
		configurable: true,
	});
	Object.defineProperty(text, "previousSibling", {
		get() {
			calls++;
			throw Error("previousSibling");
		},
		configurable: true,
	});
	Object.defineProperty(text, "nextSibling", {
		get() {
			calls++;
			throw Error("nextSibling");
		},
		configurable: true,
	});
	Object.defineProperty(parent, "__children", {
		value() {
			calls++;
			throw Error("children");
		},
		configurable: true,
	});
	Object.defineProperty(xml, "__children", {
		value() {
			calls++;
			throw Error("document children");
		},
		configurable: true,
	});
	const indexOf = Array.prototype.indexOf;
	let guarded;
	try {
		Array.prototype.indexOf = function () {
			calls++;
			throw Error("indexOf");
		};
		guarded = [
			siblings(text),
			xml.childElementCount,
			xml.firstElementChild === parent,
		];
	} finally {
		Array.prototype.indexOf = indexOf;
		delete parent.__children;
		delete xml.__children;
	}
	out.overrides = [guarded, calls];
	return out;
});
