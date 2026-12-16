(() => {
	const factories = {
		parsedIso: () =>
			new DOMParser().parseFromString(
				'<?xml version="1.0" encoding="ISO-8859-1" standalone="yes"?><root><child/></root>',
				"application/xml",
			),
		parsedUtf: () =>
			new DOMParser().parseFromString(
				'<?xml version="1.0" encoding="UTF-8" standalone="no"?><root><child/></root>',
				"application/xml",
			),
		factoryXml: () => document.implementation.createDocument(null, "root"),
		html: () => document.implementation.createHTMLDocument("local"),
	};
	const describe = (doc) => ({
		xmlEncoding: doc.xmlEncoding,
		xmlStandalone: doc.xmlStandalone,
		xmlVersion: doc.xmlVersion,
		contentType: doc.contentType,
		constructor: doc.constructor.name,
		nodeType: doc.nodeType,
		children: doc.childNodes.length,
		root: doc.documentElement?.localName ?? null,
		rootChildren: doc.documentElement?.childNodes.length ?? null,
	});
	const outcome = (run) => {
		try {
			run();
			return { ok: true };
		} catch (error) {
			return { ok: false, name: error.name };
		}
	};
	const rows = [];
	for (const [kind, factory] of Object.entries(factories)) {
		const source = factory();
		for (const stage of ["initial", "mutated", "rejectedVersion"]) {
			let mutation = null;
			if (stage === "mutated") {
				source.xmlStandalone = !source.xmlStandalone;
				mutation = outcome(() => {
					source.xmlVersion = "1.0";
				});
			}
			if (stage === "rejectedVersion")
				mutation = outcome(() => {
					source.xmlVersion = "1.1";
				});
			const shallow = source.cloneNode(false),
				deep = source.cloneNode(true);
			const derived = source.implementation.createDocument(null, "derived");
			rows.push({
				kind,
				stage,
				mutation,
				source: describe(source),
				shallow: describe(shallow),
				deep: describe(deep),
				derived: describe(derived),
				distinct: shallow !== source && deep !== source && shallow !== deep,
				independent:
					deep.documentElement === null ||
					deep.documentElement !== source.documentElement,
			});
		}
	}
	return rows;
})();
