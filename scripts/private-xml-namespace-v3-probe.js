(() => {
	const out = [];
	for (const mode of [
		"unbound",
		"explicit-conflict",
		"explicit-match",
		"inherited",
		"default",
		"no-prefix",
		"default-conflict",
		"default-unbind",
	]) {
		const doc = document.implementation.createDocument(
				mode === "default-unbind" ? "urn:outer" : null,
				"root",
			),
			root = doc.documentElement;
		const element = doc.createElementNS(
			mode === "default" ? "urn:element" : null,
			"host",
		);
		const node = ["default", "default-conflict", "default-unbind"].includes(
			mode,
		)
			? element
			: doc.createElementNS("urn:element", "p:host");
		if (mode === "default-conflict")
			node.setAttributeNS(
				"http://www.w3.org/2000/xmlns/",
				"xmlns",
				"urn:wrong",
			);
		if (mode === "explicit-conflict")
			node.setAttributeNS(
				"http://www.w3.org/2000/xmlns/",
				"xmlns:p",
				"urn:declared",
			);
		if (mode === "explicit-match")
			node.setAttributeNS(
				"http://www.w3.org/2000/xmlns/",
				"xmlns:p",
				"urn:element",
			);
		if (mode === "inherited")
			root.setAttributeNS(
				"http://www.w3.org/2000/xmlns/",
				"xmlns:p",
				"urn:element",
			);
		node.setAttributeNS("urn:attr", mode === "no-prefix" ? "x" : "p:x", "A");
		root.appendChild(node);
		out.push([
			mode,
			node.outerHTML,
			root.outerHTML,
			new XMLSerializer().serializeToString(root),
			node.getAttributeNodeNS("urn:attr", "x").name,
		]);
	}
	const receivers = [];
	for (const field of ["value", "nodeValue", "textContent"])
		for (const inherited of [false, true]) {
			const receiver = inherited ? Object.create(Attr.prototype) : {};
			let prototype = Attr.prototype,
				descriptor;
			while (!descriptor) {
				descriptor = Object.getOwnPropertyDescriptor(prototype, field);
				prototype = Object.getPrototypeOf(prototype);
			}
			const setter = descriptor.set;
			let calls = 0,
				error = "none";
			try {
				setter.call(receiver, {
					toString() {
						calls++;
						throw Error("convert");
					},
				});
			} catch (caught) {
				error = caught.name;
			}
			receivers.push([field, inherited, error, calls]);
		}
	return { namespaces: out, receivers };
})();
