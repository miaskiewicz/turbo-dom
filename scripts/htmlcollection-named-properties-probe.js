((win) => {
	const doc = win.document,
		root = doc.createElement("main");
	root.innerHTML = '<i id="named"></i><b></b>';
	const list = root.children,
		first = root.firstChild;
	const call = (fn) => {
		try {
			return fn();
		} catch (error) {
			return error.name;
		}
	};
	const label = (value) => (value === first ? "first" : value);
	const inherited = Object.create(list);
	const result = {
		namedDelete: Reflect.deleteProperty(list, "named"),
		namedAfterDelete: label(list.named),
		looseDelete: Function("list", "return delete list.named")(list),
		strictDelete: call(() =>
			Function("list", '"use strict"; delete list.named')(list),
		),
		inheritedSet: Reflect.set(inherited, "named", "own"),
		inheritedOwn: Object.hasOwn(inherited, "named"),
		inheritedValue: label(inherited.named),
		baseValue: label(list.named),
		looseInherited: call(() => {
			const child = Object.create(list);
			Function("child", 'child.named="own"')(child);
			return [Object.hasOwn(child, "named"), label(child.named)];
		}),
		strictInherited: call(() => {
			const child = Object.create(list);
			Function("child", '"use strict";child.named="own"')(child);
			return [Object.hasOwn(child, "named"), label(child.named)];
		}),
	};
	list.future = "expando";
	first.id = "future";
	result.expando = [
		list.future,
		Reflect.deleteProperty(list, "future"),
		label(list.future),
	];
	const proto = Object.getPrototypeOf(list),
		old = Object.getOwnPropertyDescriptor(proto, "future");
	try {
		Object.defineProperty(proto, "future", {
			value: "prototype",
			writable: true,
			configurable: true,
		});
		const child = Object.create(list);
		result.hidden = [
			Reflect.deleteProperty(list, "future"),
			Reflect.set(child, "future", "own"),
			child.future,
			list.future,
		];
	} finally {
		if (old) Object.defineProperty(proto, "future", old);
		else delete proto.future;
	}
	let calls = 0;
	for (const key of ["ownerDocument", "getAttribute", "getAttributeNS"])
		Object.defineProperty(first, key, {
			configurable: true,
			get() {
				calls++;
				throw Error("guest");
			},
		});
	const child = Object.create(list);
	result.private = [
		Reflect.deleteProperty(list, "future"),
		Reflect.set(child, "future", "own"),
		label(child.future),
		calls,
	];
	return result;
})(globalThis);
