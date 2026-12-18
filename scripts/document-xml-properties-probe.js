(() => {
	const properties = ["xmlEncoding", "xmlStandalone", "xmlVersion"];
	const make = {
		html: () => document.implementation.createHTMLDocument("local"),
		xml: () => document.implementation.createDocument(null, "root"),
		parsed: () =>
			new DOMParser().parseFromString(
				'<?xml version="1.0" encoding="ISO-8859-1" standalone="yes"?><root/>',
				"application/xml",
			),
	};
	const outcome = (run) => {
		try {
			const value = run();
			return {
				ok: true,
				type: typeof value,
				value: value === undefined ? "[undefined]" : value,
			};
		} catch (error) {
			return {
				ok: false,
				name: error.name,
				typeError: error instanceof TypeError,
			};
		}
	};
	const descriptors = [],
		values = [],
		brands = [],
		writes = [];
	for (const key of properties) {
		const descriptor = Object.getOwnPropertyDescriptor(Document.prototype, key);
		descriptors.push({
			key,
			own: !!descriptor,
			enumerable: descriptor?.enumerable,
			configurable: descriptor?.configurable,
			getter: descriptor?.get
				? { name: descriptor.get.name, length: descriptor.get.length }
				: null,
			setter: descriptor?.set
				? { name: descriptor.set.name, length: descriptor.set.length }
				: null,
		});
		for (const [kind, factory] of Object.entries(make)) {
			const doc = factory();
			values.push({
				key,
				kind,
				value: outcome(() => doc[key]),
				getter: descriptor?.get
					? outcome(() => descriptor.get.call(doc))
					: null,
				own: Object.hasOwn(doc, key),
			});
		}
		let reads = 0;
		const hostile = {
			get nodeType() {
				reads++;
				throw new Error("guest");
			},
			get ownerDocument() {
				reads++;
				throw new Error("guest");
			},
		};
		for (const [kind, receiver] of [
			["plain", {}],
			["hostile", hostile],
			["prototype", Object.create(Document.prototype)],
			["element", make.xml().documentElement],
			["proxy", new Proxy(make.xml(), {})],
			["null", null],
			["undefined", undefined],
		]) {
			brands.push({
				key,
				kind,
				get: descriptor?.get
					? outcome(() => descriptor.get.call(receiver))
					: null,
				set: descriptor?.set
					? outcome(() => descriptor.set.call(receiver, "1.0"))
					: null,
			});
		}
		brands.push({ key, kind: "hostile-reads", reads });
		const inputs =
			key === "xmlStandalone"
				? [false, true, "false", 0, 1, null, undefined]
				: key === "xmlVersion"
					? ["1.0", "1.1", "2.0", null, undefined]
					: ["UTF-16", null, undefined];
		for (const [kind, factory] of Object.entries(make))
			for (const input of inputs) {
				const doc = factory();
				const before = outcome(() => doc[key]);
				const reflect = outcome(() => Reflect.set(doc, key, input));
				const strict = outcome(() => {
					"use strict";
					doc[key] = input;
				});
				const direct = descriptor?.set
					? outcome(() => descriptor.set.call(doc, input))
					: null;
				writes.push({
					key,
					kind,
					input: {
						type: typeof input,
						value: input === undefined ? "[undefined]" : input,
					},
					before,
					reflect,
					strict,
					direct,
					after: outcome(() => doc[key]),
					own: Object.hasOwn(doc, key),
				});
			}
	}
	return { descriptors, values, brands, writes };
})();
