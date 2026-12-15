((win) => {
	const d = win.document,
		xml = d.implementation.createDocument(null, "root"),
		rows = [];
	const equal = (a, b) => a.isEqualNode(b);
	const types = [
		d.createElement("x"),
		d.createAttribute("a"),
		d.createTextNode("x"),
		xml.createCDATASection("x"),
		d.createProcessingInstruction("x", "x"),
		d.createComment("x"),
		d.implementation.createDocumentType("x", "", ""),
		d.createDocumentFragment(),
		d.implementation.createDocument(null, ""),
	];
	rows.push({ kinds: types.map((a) => types.map((b) => equal(a, b))) });
	rows.push({ nulls: [equal(types[0], null), equal(types[0], undefined)] });
	const errors = [];
	for (const value of [false, 3, "x", {}, Object.create(win.Node.prototype)])
		try {
			equal(types[0], value);
		} catch (error) {
			errors.push(error.name);
		}
	try {
		types[0].isEqualNode();
	} catch (error) {
		errors.push(error.name);
	}
	try {
		win.Node.prototype.isEqualNode.call({}, types[0]);
	} catch (error) {
		errors.push(error.name);
	}
	rows.push({ errors });
	for (const field of ["name", "publicId", "systemId"]) {
		const a = d.implementation.createDocumentType("x", "p", "s"),
			b = d.implementation.createDocumentType(
				field === "name" ? "y" : "x",
				field === "publicId" ? "q" : "p",
				field === "systemId" ? "t" : "s",
			);
		rows.push({ doctype: field, equal: equal(a, b) });
	}
	{
		const a = d.createElementNS("urn:a", "p:x"),
			b = d.createElementNS("urn:a", "p:x"),
			c = d.createElementNS("urn:a", "q:x"),
			z = d.createElementNS("urn:b", "p:x");
		a.setAttributeNS("urn:attr", "p:a", "x");
		b.setAttributeNS("urn:attr", "q:a", "x");
		rows.push({ element: [equal(a, b), equal(a, c), equal(a, z)] });
		b.setAttribute("b", "2");
		a.setAttribute("b", "2");
		rows.push({ attributeOrder: equal(a, b) });
		b.setAttribute("b", "3");
		rows.push({ attributeValue: equal(a, b) });
		a.removeAttribute("b");
		rows.push({ attributeCount: equal(a, b) });
	}
	{
		const a = d.createAttributeNS("urn:a", "p:x"),
			b = d.createAttributeNS("urn:a", "q:x"),
			c = d.createAttributeNS("urn:b", "p:x");
		a.value = b.value = c.value = "v";
		rows.push({ attrs: [equal(a, b), equal(a, c)] });
		b.value = "z";
		rows.push({ attrValue: equal(a, b) });
	}
	{
		const a = d.createProcessingInstruction("x", "v"),
			b = d.createProcessingInstruction("x", "v"),
			c = d.createProcessingInstruction("y", "v");
		rows.push({ pi: [equal(a, b), equal(a, c)] });
		b.data = "z";
		rows.push({ piData: equal(a, b) });
	}
	{
		const a = d.createElement("div"),
			b = d.createElement("div");
		a.innerHTML = b.innerHTML = "<a>x</a><b>y</b>";
		rows.push({ children: equal(a, b) });
		b.firstChild.firstChild.data = "z";
		rows.push({ descendant: equal(a, b) });
		b.firstChild.remove();
		rows.push({ childCount: equal(a, b) });
	}
	{
		const a = d.createElement("div"),
			b = d.createElement("div");
		const shadow = a.attachShadow({ mode: "open" });
		shadow.appendChild(d.createTextNode("x"));
		const fragment = d.createDocumentFragment();
		fragment.appendChild(d.createTextNode("x"));
		rows.push({ shadow: [equal(a, b), equal(shadow, fragment)] });
		const t = d.createElement("template"),
			u = d.createElement("template");
		t.content.appendChild(d.createTextNode("x"));
		rows.push({ template: equal(t, u) });
	}
	{
		let calls = 0;
		const poison = (n, keys) => {
			for (const key of keys)
				Object.defineProperty(n, key, {
					get() {
						calls++;
						throw Error("guest " + key);
					},
					configurable: true,
				});
		};
		const a = d.createElementNS("urn:a", "p:x"),
			b = d.createElementNS("urn:a", "p:x");
		a.setAttribute("a", "1");
		b.setAttribute("a", "1");
		poison(a, [
			"nodeType",
			"localName",
			"prefix",
			"namespaceURI",
			"attributes",
			"childNodes",
			"__attrs",
			"__kids",
			"__prefix",
			"__ns",
		]);
		rows.push({ privateElement: equal(a, b), calls });
		const text = d.createTextNode("x"),
			copy = d.createTextNode("x");
		poison(text, ["nodeType", "data", "nodeValue", "textContent", "_data"]);
		rows.push({ privateText: equal(text, copy), calls });
		text.appendData("y");
		copy.appendData("y");
		rows.push({ privateTextWrite: equal(text, copy), calls });
		const pi = d.createProcessingInstruction("x", "v"),
			pi2 = d.createProcessingInstruction("x", "v");
		poison(pi, ["target", "data", "_data"]);
		rows.push({ privatePi: equal(pi, pi2), calls });
		const doctype = d.implementation.createDocumentType("x", "p", "s"),
			doctype2 = d.implementation.createDocumentType("x", "p", "s");
		poison(doctype, ["name", "publicId", "systemId"]);
		rows.push({ privateDoctype: equal(doctype, doctype2), calls });
		const attr = d.createAttributeNS("urn:a", "p:x"),
			attr2 = d.createAttributeNS("urn:a", "q:x");
		poison(attr, ["namespaceURI", "localName", "value", "nodeValue"]);
		rows.push({ privateAttr: equal(attr, attr2), calls });
	}
	for (const method of ["appendChild", "insertBefore", "replaceChild"])
		for (const kind of ["attr", "document"]) {
			const parent = d.createElement("div"),
				child = d.createElement("i");
			parent.appendChild(child);
			const node =
				kind === "attr"
					? d.createAttribute("x")
					: d.implementation.createDocument(null, "x");
			let error;
			try {
				method === "appendChild"
					? parent[method](node)
					: parent[method](node, child);
			} catch (e) {
				error = e.name;
			}
			rows.push({
				method,
				kind,
				error,
				kept: parent.firstChild === child,
				detached: node.parentNode === null,
			});
		}
	{
		const attr = d.createAttribute("x"),
			child = d.createElement("i"),
			replacement = d.createElement("b"),
			errors = [];
		for (const parent of [
			attr,
			d.createTextNode("x"),
			d.createComment("x"),
			d.createProcessingInstruction("x", "x"),
			d.implementation.createDocumentType("x", "", ""),
		])
			try {
				parent.replaceChild(replacement, child);
			} catch (error) {
				errors.push(error.name);
			}
		rows.push({ leafParents: errors });
	}
	return rows;
})(globalThis);
