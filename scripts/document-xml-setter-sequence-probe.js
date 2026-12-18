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
	const operations = [
		["standaloneTrue", "xmlStandalone", true],
		["standaloneFalse", "xmlStandalone", false],
		["standaloneTrueAgain", "xmlStandalone", true],
		["standaloneNull", "xmlStandalone", null],
		["version10", "xmlVersion", "1.0"],
		["standaloneTrueVersioned", "xmlStandalone", true],
		["version10Standalone", "xmlVersion", "1.0"],
		["version11Rejected", "xmlVersion", "1.1"],
		["standaloneFalseFinal", "xmlStandalone", false],
	];
	const rows = [];
	for (const [kind, factory] of Object.entries(factories)) {
		const source = factory();
		rows.push({ kind, name: "initial", after: describe(source) });
		for (const [name, key, input] of operations) {
			let outcome;
			try {
				source[key] = input;
				outcome = { ok: true };
			} catch (error) {
				outcome = { ok: false, name: error.name };
			}
			rows.push({
				kind,
				name,
				key,
				input,
				outcome,
				after: describe(source),
				shallow: describe(source.cloneNode(false)),
				deep: describe(source.cloneNode(true)),
			});
		}
	}
	return rows;
})();
