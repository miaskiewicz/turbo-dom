(() => {
	const namespaces = [
		"http://www.w3.org/1999/xhtml",
		"http://www.w3.org/2000/svg",
		"http://www.w3.org/1998/Math/MathML",
		"http://example.com/",
		"",
	];
	const tags = ["a", "area", "link", "iframe", "output", "td", "th"];
	const properties = ["classList", "relList", "htmlFor", "sandbox", "sizes"];
	const matrix = [];
	for (const ns of namespaces)
		for (const tag of tags) {
			const el = document.createElementNS(ns, tag);
			for (const property of properties)
				matrix.push([
					ns,
					tag,
					property,
					property in el,
					Object.prototype.toString.call(el[property]),
				]);
		}
	const candidates = [
		"",
		"NOOPENER",
		"noopener",
		"noreferrer",
		"opener",
		"alternate",
		"author",
		"bookmark",
		"canonical",
		"compression-dictionary",
		"dns-prefetch",
		"external",
		"help",
		"icon",
		"license",
		"manifest",
		"modulepreload",
		"next",
		"nofollow",
		"pingback",
		"preconnect",
		"prefetch",
		"preload",
		"prerender",
		"prev",
		"privacy-policy",
		"search",
		"stylesheet",
		"tag",
		"terms-of-service",
		"apple-touch-icon",
		"apple-touch-icon-precomposed",
		"expect",
		"allow-downloads",
		"allow-forms",
		"allow-modals",
		"allow-orientation-lock",
		"allow-pointer-lock",
		"allow-popups",
		"allow-popups-to-escape-sandbox",
		"allow-presentation",
		"allow-same-origin",
		"allow-scripts",
		"ALLOW-SCRIPTS",
		"allow-storage-access-by-user-activation",
		"allow-top-navigation",
		"allow-top-navigation-by-user-activation",
		"allow-top-navigation-to-custom-protocols",
		"allow-same-site-none-cookies",
		"allow-pointer-locK",
	];
	const call = (fn) => {
		try {
			return { value: fn() };
		} catch (error) {
			return { error: error.name };
		}
	};
	const descriptor = (el, key) => {
		for (
			let proto = Object.getPrototypeOf(el);
			proto;
			proto = Object.getPrototypeOf(proto)
		) {
			const d = Object.getOwnPropertyDescriptor(proto, key);
			if (d) return d;
		}
		throw Error("missing descriptor");
	};
	const get = Element.prototype.getAttributeNS,
		set = Element.prototype.setAttributeNS;
	const cases = [];
	for (const [ns, tag, property, attr] of [
		[namespaces[0], "a", "classList", "class"],
		[namespaces[0], "a", "relList", "rel"],
		[namespaces[0], "area", "relList", "rel"],
		[namespaces[0], "link", "relList", "rel"],
		[namespaces[0], "link", "sizes", "sizes"],
		[namespaces[0], "iframe", "sandbox", "sandbox"],
		[namespaces[0], "output", "htmlFor", "for"],
		[namespaces[0], "form", "relList", "rel"],
		[namespaces[1], "a", "relList", "rel"],
	]) {
		const el = document.createElementNS(ns, tag),
			list = el[property],
			d = descriptor(el, property),
			out = {
				ns,
				tag,
				property,
				attr,
				constructor: el.constructor.name,
				same: list === el[property],
				distinct: list !== el.classList || property === "classList",
				listConstructor: list.constructor.name,
				global:
					typeof DOMTokenList === "function" && list instanceof DOMTokenList,
				supports: candidates.map((token) => [
					token,
					call(() => list.supports(token)),
				]),
			};
		const observer = new MutationObserver(() => {});
		observer.observe(el, { attributes: true, attributeOldValue: true });
		list.add();
		out.empty = [
			Reflect.apply(get, el, [null, attr]),
			observer
				.takeRecords()
				.map((r) => [r.attributeName, r.attributeNamespace, r.oldValue]),
		];
		Reflect.apply(set, el, ["urn:foreign", attr, "foreign"]);
		observer.takeRecords();
		list.value = " a\ta b ";
		out.value = [
			list.value,
			String(list),
			Array.from(list),
			Reflect.apply(get, el, [null, attr]),
			Reflect.apply(get, el, ["urn:foreign", attr]),
		];
		list.add("c");
		out.add = [
			list.value,
			observer
				.takeRecords()
				.map((r) => [r.attributeName, r.attributeNamespace, r.oldValue]),
		];
		const forwarded = [];
		Object.defineProperty(list, "value", {
			set(v) {
				forwarded.push(v);
			},
			configurable: true,
		});
		Reflect.apply(d.set, el, ["via"]);
		out.forward = [
			forwarded,
			Reflect.apply(get, el, [null, attr]),
			String(list),
		];
		delete list.value;
		let hooks = 0;
		for (const name of [
			"getAttributeNS",
			"setAttributeNS",
			"localName",
			"namespaceURI",
		])
			Object.defineProperty(el, name, {
				get() {
					hooks++;
					throw Error("guest");
				},
				configurable: true,
			});
		out.private = call(() => {
			const same = Reflect.apply(d.get, el, []) === list;
			list.add("private");
			return [same, list.value, hooks];
		});
		let traps = 0,
			converted = 0;
		const fake = new Proxy(
				{},
				{
					get() {
						traps++;
						throw Error("trap");
					},
				},
			),
			rhs = {
				toString() {
					converted++;
					return "x";
				},
			};
		out.forged = [
			call(() => Reflect.apply(d.get, fake, [])),
			call(() => Reflect.apply(d.set, fake, [rhs])),
			traps,
			converted,
		];
		observer.disconnect();
		cases.push(out);
	}
	const strings = [];
	for (const tag of ["label", "script", "template"]) {
		const el = document.createElement(tag);
		el.htmlFor = null;
		strings.push([
			tag,
			el.constructor.name,
			typeof el.htmlFor,
			el.htmlFor,
			el.getAttribute("for"),
		]);
	}
	const proto = DOMTokenList.prototype;
	const meta = Object.getOwnPropertyNames(proto)
		.filter((k) =>
			[
				"length",
				"value",
				"item",
				"contains",
				"add",
				"remove",
				"toggle",
				"replace",
				"supports",
				"toString",
			].includes(k),
		)
		.map((k) => {
			const d = Object.getOwnPropertyDescriptor(proto, k);
			return [
				k,
				d.enumerable,
				d.configurable,
				d.writable ?? null,
				typeof d.value === "function" ? d.value.length : null,
			];
		});
	meta.sort((a, b) => a[0].localeCompare(b[0]));
	return {
		matrix,
		cases,
		strings,
		meta,
		constructor: call(() => new DOMTokenList()),
	};
})();
