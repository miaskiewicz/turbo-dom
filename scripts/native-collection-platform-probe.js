((win) => {
	const doc = win.document;
	function fixture() {
		const root = doc.createElement("main");
		root.innerHTML = '<i id="named"></i><b></b>';
		return { root, list: root.getElementsByTagName("*") };
	}
	const label = (value) =>
		value?.nodeType === 1 ? value.localName + "#" + value.id : value;
	const describe = (list, key) => {
		const d = Object.getOwnPropertyDescriptor(list, key);
		return d
			? {
					value: label(d.value),
					writable: d.writable,
					enumerable: d.enumerable,
					configurable: d.configurable,
				}
			: null;
	};
	const actions = {
		reflectSet: (list, key) => Reflect.set(list, key, 5),
		sloppySet: (list, key) =>
			Function("list", "key", "list[key]=5;return list[key]")(list, key),
		strictSet: (list, key) =>
			Function(
				"list",
				"key",
				'"use strict";list[key]=5;return list[key]',
			)(list, key),
		reflectDefine: (list, key) =>
			Reflect.defineProperty(list, key, { value: 7 }),
		objectDefine: (list, key) =>
			Object.defineProperty(list, key, { value: 7 }) === list,
		reflectDelete: (list, key) => Reflect.deleteProperty(list, key),
		sloppyDelete: (list, key) =>
			Function("list", "key", "return delete list[key]")(list, key),
		strictDelete: (list, key) =>
			Function(
				"list",
				"key",
				'"use strict";return delete list[key]',
			)(list, key),
	};
	const rows = [];
	for (const key of ["0", "99", "named", "fresh", "4294967295"])
		for (const [operation, action] of Object.entries(actions)) {
			const { list } = fixture(),
				before = describe(list, key);
			let result;
			try {
				result = { value: label(action(list, key)) };
			} catch (error) {
				result = { error: error.name, genuine: error instanceof TypeError };
			}
			rows.push({
				key,
				operation,
				before,
				result,
				after: describe(list, key),
				value: label(list[key]) ?? null,
				ownKeys: Reflect.ownKeys(list),
			});
		}
	const { root, list } = fixture(),
		saved = list[0],
		symbol = Symbol("own");
	const live = [list.length];
	root.appendChild(doc.createElement("em"));
	live.push(list.length);
	root.firstChild.remove();
	live.push(list.length);
	Object.defineProperty(list, "expando", {
		value: 11,
		writable: false,
		enumerable: true,
		configurable: false,
	});
	list[symbol] = 12;
	const metadata = {
		class: Object.prototype.toString.call(list),
		prototype: Object.getPrototypeOf(list) === win.HTMLCollection.prototype,
		instance: list instanceof win.HTMLCollection,
		keys: Reflect.ownKeys(list).map((key) =>
			typeof key === "symbol" ? "symbol" : key,
		),
		expando: describe(list, "expando"),
		symbol: list[symbol],
		live,
		saved: saved.localName,
	};
	let fake;
	try {
		Object.getOwnPropertyDescriptor(
			win.HTMLCollection.prototype,
			"length",
		).get.call(Object.create(win.HTMLCollection.prototype));
		fake = "accepted";
	} catch (error) {
		fake = { error: error.name, genuine: error instanceof TypeError };
	}
	return { rows, metadata, fake };
})(globalThis);
