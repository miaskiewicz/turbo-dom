((win) => {
	const d = win.document,
		P = win.NamedNodeMap.prototype,
		rows = [];
	const fixture = () => {
		const el = d.createElement("div");
		el.setAttribute("a", "1");
		el.setAttribute("b", "2");
		return { el, map: el.attributes };
	};
	const outcome = (fn) => {
		try {
			return { value: fn() };
		} catch (error) {
			return { error: error.name };
		}
	};
	const desc = (o, k) => {
		const a = Object.getOwnPropertyDescriptor(o, k);
		return a
			? {
					value:
						typeof a.value === "object" && a.value !== null
							? a.value.name
							: a.value,
					writable: a.writable,
					enumerable: a.enumerable,
					configurable: a.configurable,
					get: typeof a.get,
					set: typeof a.set,
				}
			: null;
	};
	{
		const { el, map } = fixture();
		rows.push({
			type: [
				map instanceof win.NamedNodeMap,
				Object.getPrototypeOf(map) === P,
				Object.prototype.toString.call(map),
			],
			keys: Reflect.ownKeys(map).map(String),
			enumerable: Object.keys(map),
			index: desc(map, "0"),
			named: desc(map, "a"),
			length: desc(map, "length"),
			method: map.item === P.item,
		});
		el.removeAttribute("a");
		el.setAttribute("c", "3");
		rows.push({
			live: Reflect.ownKeys(map).map(String),
			same: map === el.attributes,
			missing: map.a === undefined,
			present: map.c === map.getNamedItem("c"),
		});
	}
	{
		const { el, map } = fixture();
		for (const key of [
			"item",
			"length",
			"toString",
			"constructor",
			"__proto__",
		])
			el.setAttribute(key, "v");
		el.setAttributeNS("urn:a", "p:x", "v");
		el.setAttributeNS(null, "UP", "v");
		rows.push({
			specialKeys: Reflect.ownKeys(map).map(String),
			keys: Object.keys(map),
			item: map.item === P.item,
			length: map.length,
			toString: typeof map.toString,
			prefixed: map["p:x"] === map.getNamedItemNS("urn:a", "x"),
			upper: map.UP === undefined,
		});
	}
	const operations = {
		reflectSet: (m, k) => Reflect.set(m, k, "write"),
		strictSet: (m, k) => {
			((o, p) => {
				"use strict";
				o[p] = "write";
			})(m, k);
			return true;
		},
		reflectDefine: (m, k) =>
			Reflect.defineProperty(m, k, {
				value: "defined",
				writable: false,
				enumerable: true,
				configurable: false,
			}),
		objectDefine: (m, k) => {
			Object.defineProperty(m, k, {
				value: "defined",
				writable: false,
				enumerable: true,
				configurable: false,
			});
			return true;
		},
		reflectDelete: (m, k) => Reflect.deleteProperty(m, k),
		strictDelete: (m, k) => {
			((o, p) => {
				"use strict";
				delete o[p];
			})(m, k);
			return true;
		},
	};
	for (const op of Object.keys(operations))
		for (const key of ["0", "99", "a", "new", "length"]) {
			const { map } = fixture(),
				result = outcome(() => operations[op](map, key));
			rows.push({
				op,
				key,
				result,
				descriptor: desc(map, key),
				keys: Reflect.ownKeys(map).map(String),
				a: map.getNamedItem("a")?.value,
			});
		}
	{
		const { el, map } = fixture(),
			symbol = Symbol("x");
		Object.defineProperty(map, symbol, { value: 3, configurable: false });
		Object.defineProperty(map, "expando", { value: 4, configurable: false });
		el.setAttribute("expando", "v");
		rows.push({
			frozenOwn: [map[symbol], map.expando],
			keys: Reflect.ownKeys(map).map(String),
			symbol: desc(map, symbol),
			expando: desc(map, "expando"),
			prevent: outcome(() => Reflect.preventExtensions(map)),
			preventThrow: outcome(() => Object.preventExtensions(map)),
			extensible: Object.isExtensible(map),
		});
	}
	{
		const { map } = fixture(),
			base = Object.create(map);
		rows.push({
			prototypeLength: outcome(() => base.length),
			prototypeIndex: base[0] === map[0],
			prototypeNamed: base.a === map.a,
			receiverWrite: outcome(() => Reflect.set(map, "a", "own", base)),
			own: desc(base, "a"),
		});
	}
	{
		const { el, map } = fixture();
		map.expando = 7;
		el.setAttribute("expando", "v");
		rows.push({
			ownBefore: [map.expando, desc(map, "expando")],
			write: outcome(() => Reflect.set(map, "expando", 8)),
			deleted: outcome(() => Reflect.deleteProperty(map, "expando")),
			revealed: map.expando === map.getNamedItem("expando"),
		});
	}
	{
		const { map } = fixture();
		Object.setPrototypeOf(map, null);
		rows.push({
			nullPrototypeKeys: Reflect.ownKeys(map).map(String),
			get: P.getNamedItem.call(map, "a").value,
			length: Object.getOwnPropertyDescriptor(P, "length").get.call(map),
		});
	}
	{
		const container = d.createElement("div");
		container.innerHTML = '<i 0="x" 01="y" 100="z"></i>';
		const map = container.firstChild.attributes;
		rows.push({
			numericNames: Reflect.ownKeys(map),
			numericLookup: [map[0].name, map["01"]?.name, map["100"] === undefined],
			desc: desc(map, "100"),
		});
	}
	{
		const { el, map } = fixture();
		let calls = 0;
		const bad = () => {
			calls++;
			throw Error("guest");
		};
		for (const key of [
			"getAttributeNode",
			"getAttributeNodeNS",
			"setAttributeNode",
			"setAttributeNodeNS",
			"removeAttributeNode",
			"__attrs",
			"ownerDocument",
		])
			Object.defineProperty(el, key, { get: bad, configurable: true });
		map.setNamedItem(d.createAttribute("c"));
		rows.push({
			private: [
				map.length,
				map.getNamedItem("a").value,
				map.getNamedItemNS(null, "b").value,
				map.c === map.getNamedItem("c"),
			],
			calls,
		});
	}
	{
		const { map } = fixture(),
			errors = [];
		let calls = 0;
		const value = {
				toString() {
					calls++;
					return "a";
				},
			},
			fake = new Proxy(
				{},
				{
					get() {
						calls++;
						throw Error("guest");
					},
				},
			);
		for (const name of [
			"item",
			"getNamedItem",
			"getNamedItemNS",
			"setNamedItem",
			"setNamedItemNS",
			"removeNamedItem",
			"removeNamedItemNS",
		])
			for (const receiver of [fake, Object.create(map)])
				errors.push(outcome(() => P[name].call(receiver, value, value)));
		errors.push(
			outcome(() =>
				Object.getOwnPropertyDescriptor(P, "length").get.call(fake),
			),
		);
		rows.push({ brands: errors, calls });
	}
	{
		const { map } = fixture(),
			missing = [];
		for (const name of [
			"item",
			"getNamedItem",
			"getNamedItemNS",
			"setNamedItem",
			"setNamedItemNS",
			"removeNamedItem",
			"removeNamedItemNS",
		])
			missing.push(outcome(() => P[name].call(map)));
		rows.push({ missing });
	}
	return rows;
})(globalThis);
