(() => {
	const out = [];
	for (const mode of [
		"unbound",
		"explicit-conflict",
		"explicit-match",
		"inherited",
		"default",
		"no-prefix",
	]) {
		const doc = document.implementation.createDocument(null, "root"),
			root = doc.documentElement;
		const element = doc.createElementNS(
			mode === "default" ? "urn:element" : null,
			"host",
		);
		const node =
			mode === "default"
				? element
				: doc.createElementNS("urn:element", "p:host");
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
	return out;
})();
