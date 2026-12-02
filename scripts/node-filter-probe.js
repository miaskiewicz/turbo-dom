(() => {
	const N = NodeFilter;
	const failure = (fn) => {
		try {
			fn();
		} catch (error) {
			return [error.name, error.message];
		}
	};
	return {
		type: typeof N,
		name: N.name,
		length: N.length,
		hasPrototype: Object.hasOwn(N, "prototype"),
		functionPrototype: Object.getPrototypeOf(N) === Function.prototype,
		constants: Object.fromEntries(
			Object.keys(N).map((name) => [
				name,
				Object.getOwnPropertyDescriptor(N, name),
			]),
		),
		call: failure(() => N()),
		construct: failure(() => new N()),
		hasAcceptNode: Object.hasOwn(N, "acceptNode"),
	};
})();
