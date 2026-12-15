((win) => {
	const doc = win.document,
		rows = [];
	const run = (kind) => {
		const root = doc.createElement("main");
		root.innerHTML = '<i id="named"></i><b></b>';
		const list = kind === "HTMLCollection" ? root.children : root.childNodes;
		const label = (v) =>
			v === root.firstChild ? "first" : v === root.lastChild ? "last" : v;
		const outcome = (fn) => {
			try {
				return fn();
			} catch (error) {
				return error.name;
			}
		};
		const keys = ["0", "2", "named", "extra"];
		for (const key of keys) {
			rows.push({
				kind,
				key,
				descriptor: Object.getOwnPropertyDescriptor(list, key)
					? Object.fromEntries(
							Object.entries(Object.getOwnPropertyDescriptor(list, key)).map(
								([k, v]) => [k, k === "value" ? label(v) : v],
							),
						)
					: null,
				set: outcome(() => Reflect.set(list, key, "write")),
				value: label(list[key]),
				define: outcome(() =>
					Reflect.defineProperty(list, key, {
						value: "define",
						writable: true,
						configurable: true,
					}),
				),
				after: label(list[key]),
				delete: outcome(() => Reflect.deleteProperty(list, key)),
			});
		}
		const inherited = Object.create(list);
		for (const key of ["0", "2", "named"])
			rows.push({
				kind,
				inherited: key,
				set: Reflect.set(inherited, key, "own"),
				own: Object.hasOwn(inherited, key),
				value: inherited[key],
				base: label(list[key]),
			});
		const future = "future";
		list[future] = "expando";
		root.firstChild.id = future;
		rows.push({
			kind,
			future: label(list[future]),
			delete: Reflect.deleteProperty(list, future),
			revealed: label(list[future]),
		});
		const symbol = Symbol("own");
		list[symbol] = 3;
		rows.push({
			kind,
			symbol: list[symbol],
			delete: Reflect.deleteProperty(list, symbol),
			extensible: Object.isExtensible(list),
			prevent: Reflect.preventExtensions(list),
		});
	};
	run("HTMLCollection");
	run("NodeList");
	return rows;
})(globalThis);
