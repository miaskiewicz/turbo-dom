(() => {
	const factories = {
		html: () => document.implementation.createHTMLDocument("local"),
		xml: () => document.implementation.createDocument(null, "root"),
	};
	const describe = (doc) => ({
		contentType: doc.contentType,
		constructor: doc.constructor.name,
		htmlBrand: doc instanceof HTMLDocument,
		xmlBrand: doc instanceof XMLDocument,
		documentBrand: doc instanceof Document,
		xmlEncoding: doc.xmlEncoding,
		xmlStandalone: doc.xmlStandalone,
		xmlVersion: doc.xmlVersion,
		createdName: doc.createElement("MiXeD").localName,
		createdNamespace: doc.createElement("MiXeD").namespaceURI,
		rootNamespace: doc.documentElement?.namespaceURI ?? null,
	});
	const cases = [
		["standaloneFalse", "xmlStandalone", false],
		["standaloneTrue", "xmlStandalone", true],
		["standaloneStringFalse", "xmlStandalone", "false"],
		["standaloneNull", "xmlStandalone", null],
		["version10", "xmlVersion", "1.0"],
		["version11", "xmlVersion", "1.1"],
		["versionTrue", "xmlVersion", true],
		["versionFalse", "xmlVersion", false],
		["versionNull", "xmlVersion", null],
	];
	const rows = [];
	for (const [kind, factory] of Object.entries(factories))
		for (const [name, key, input] of cases) {
			const source = factory(),
				before = describe(source);
			let outcome;
			try {
				source[key] = input;
				outcome = { ok: true };
			} catch (error) {
				outcome = {
					ok: false,
					name: error.name,
					typeError: error instanceof TypeError,
				};
			}
			rows.push({
				kind,
				name,
				key,
				input,
				before,
				outcome,
				after: describe(source),
				shallow: describe(source.cloneNode(false)),
				deep: describe(source.cloneNode(true)),
			});
		}
	return rows;
})();
