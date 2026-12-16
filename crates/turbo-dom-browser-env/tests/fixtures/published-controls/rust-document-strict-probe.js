((win) => {
	const d = win.document,
		rows = [];
	for (const [ns, name] of [
		[null, "f::oo"],
		["urn:x", "f::oo"],
		["urn:x", "f:o:o"],
		["urn:x", "prefix::local"],
		[null, ":foo"],
		["urn:x", "foo:"],
		[null, "a:b:c"],
		["urn:x", "xml:a:b"],
		["http://www.w3.org/XML/1998/namespace", "xml:a:b"],
		["urn:x", "a:b c"],
		["urn:x", "a:b/c"],
	]) {
		try {
			const x = d.implementation.createDocument(ns, name).documentElement;
			rows.push([ns, name, x.namespaceURI, x.prefix, x.localName, x.nodeName]);
		} catch (e) {
			rows.push([ns, name, e.name, e.code]);
		}
	}
	for (const [mime, markup] of [
		[
			"application/xml",
			'<root><base href="https://example.test/first/"/></root>',
		],
		[
			"application/xhtml+xml",
			'<html xmlns="http://www.w3.org/1999/xhtml"><head><base href="https://example.test/first/"/></head><body/></html>',
		],
	]) {
		const x = new win.DOMParser().parseFromString(markup, mime),
			s = x.cloneNode(false),
			c = x.cloneNode(true);
		rows.push([
			mime,
			"clone",
			x.baseURI === s.baseURI,
			x.baseURI === c.baseURI,
			s.URL === x.URL,
			c.URL === x.URL,
		]);
		const root = s.createElementNS("http://www.w3.org/1999/xhtml", "html"),
			base = s.createElementNS("http://www.w3.org/1999/xhtml", "base");
		base.setAttribute("href", "https://example.test/second/");
		root.append(base);
		s.append(root);
		rows.push([mime, "override", s.baseURI]);
		base.remove();
		rows.push([mime, "restored", s.baseURI === x.baseURI]);
	}
	return rows;
})(globalThis);
