(() => {
	const C = globalThis.NamedNodeMap,
		P = C.prototype;
	const describe = (object, key) => {
		const d = Object.getOwnPropertyDescriptor(object, key);
		return d
			? {
					enumerable: d.enumerable,
					configurable: d.configurable,
					writable: d.writable,
					get: typeof d.get,
					set: typeof d.set,
					value: typeof d.value,
					name:
						typeof d.value === "function"
							? d.value.name
							: typeof d.get === "function"
								? d.get.name
								: typeof d.value === "string"
									? d.value
									: undefined,
					length:
						typeof d.value === "function"
							? d.value.length
							: typeof d.get === "function"
								? d.get.length
								: undefined,
				}
			: null;
	};
	return {
		constructor: {
			name: C.name,
			length: C.length,
			prototype: describe(C, "prototype"),
		},
		prototypeKeys: Reflect.ownKeys(P).map(String),
		members: Object.getOwnPropertyNames(P).map((name) => [
			name,
			describe(P, name),
		]),
		iterator: describe(P, Symbol.iterator),
		tag: describe(P, Symbol.toStringTag),
		arrayIterator: P[Symbol.iterator] === Array.prototype.values,
	};
})();
