(() => {
	const results = [];
	const attrOwner = Object.getOwnPropertyDescriptor(
		Attr.prototype,
		"ownerElement",
	).get;
	for (const mode of ["owner-getter", "remove-method"]) {
		const source = document.implementation.createHTMLDocument("");
		const target = document.implementation.createHTMLDocument("");
		const element = source.createElement("div");
		element.setAttribute("data-x", "old");
		const attr = element.getAttributeNode("data-x");
		let calls = 0,
			error = null;
		if (mode === "owner-getter")
			Object.defineProperty(attr, "ownerElement", {
				get() {
					calls++;
					throw Error("owner");
				},
			});
		else
			Object.defineProperty(element, "removeAttributeNode", {
				get() {
					calls++;
					throw Error("remove");
				},
			});
		try {
			target.adoptNode(attr);
		} catch (e) {
			error = e.name;
		}
		results.push({
			mode,
			calls,
			error,
			removed: !element.hasAttribute("data-x"),
			detached: Reflect.apply(attrOwner, attr, []) === null,
			owner: attr.ownerDocument === target,
			value: attr.value,
		});
	}
	const input = document.createElement("input");
	input.setAttribute("type", "checkbox");
	const observer = new MutationObserver(() => {});
	observer.observe(input, { attributes: true, attributeOldValue: true });
	let calls = 0,
		error = null;
	for (const name of ["localName", "getAttribute"])
		Object.defineProperty(input, name, {
			get() {
				calls++;
				throw Error(name);
			},
		});
	try {
		input.setAttribute("type", "text");
	} catch (e) {
		error = e.name;
	}
	results.push({
		mode: "input-type",
		calls,
		error,
		value: input.getAttributeNS(null, "type"),
		start: input.selectionStart,
		records: observer
			.takeRecords()
			.map((record) => [record.attributeName, record.oldValue]),
	});
	return results;
})();
