(() => {
	const attempt = (value) => {
		try {
			return { value: new CompositionEvent("x", { detail: value }).detail };
		} catch (error) {
			return { error: error.name };
		}
	};
	let calls = 0;
	const result = [
		attempt(1n),
		attempt(Object(1n)),
		attempt({
			[Symbol.toPrimitive]() {
				calls++;
				return 1n;
			},
		}),
		attempt("4"),
		attempt(-4.9),
	];
	const shared = [
		[MouseEvent, "clientX"],
		[PointerEvent, "pointerId"],
		[WheelEvent, "deltaY"],
		[ProgressEvent, "loaded"],
	].map(([Constructor, key]) => {
		const reads = [];
		const value = {
			valueOf() {
				reads.push("valueOf");
				throw new RangeError();
			},
		};
		try {
			new Constructor("x", { [key]: value });
			return { reads, error: null };
		} catch (error) {
			return { reads, error: error.name };
		}
	});
	return { result, calls, shared };
})();
