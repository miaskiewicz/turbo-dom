((win) => {
	const doc = win.document,
		rows = [];
	for (const [namespace, name] of [
		["http://www.w3.org/1999/xhtml", "p:font"],
		["http://www.w3.org/2000/svg", "s:g"],
		["urn:test", "u:item"],
	]) {
		const node = doc.createElementNS(namespace, name),
			oldPrefix = Object.getOwnPropertyDescriptor(
				win.Element.prototype,
				"__prefix",
			),
			oldGet = Object.getOwnPropertyDescriptor(Object.prototype, "get"),
			oldSet = Object.getOwnPropertyDescriptor(Object.prototype, "set");
		let setters = 0,
			descriptors = 0,
			error = null,
			copies = [];
		try {
			Object.defineProperty(win.Element.prototype, "__prefix", {
				__proto__: null,
				configurable: true,
				set() {
					setters++;
					throw Error("guest prefix setter");
				},
			});
			for (const key of ["get", "set"])
				Object.defineProperty(Object.prototype, key, {
					__proto__: null,
					configurable: true,
					get() {
						descriptors++;
						throw Error("guest descriptor getter");
					},
				});
			copies = [
				win.Node.prototype.cloneNode.call(node, true),
				doc.importNode(node, true),
			].map((copy) => [copy.prefix, copy.localName, copy.namespaceURI]);
		} catch (caught) {
			error = caught.name;
		} finally {
			Reflect.deleteProperty(Object.prototype, "get");
			Reflect.deleteProperty(Object.prototype, "set");
			if (oldGet) Object.defineProperty(Object.prototype, "get", oldGet);
			if (oldSet) Object.defineProperty(Object.prototype, "set", oldSet);
			if (oldPrefix)
				Object.defineProperty(win.Element.prototype, "__prefix", oldPrefix);
			else Reflect.deleteProperty(win.Element.prototype, "__prefix");
		}
		rows.push({ namespace, name, setters, descriptors, error, copies });
	}
	return rows;
})(globalThis);
