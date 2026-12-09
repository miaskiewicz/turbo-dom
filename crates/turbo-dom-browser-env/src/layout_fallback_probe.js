(async () => {
	const names = [
		"scrollWidth",
		"scrollHeight",
		"clientWidth",
		"clientHeight",
		"clientLeft",
		"clientTop",
	];
	const html = document.createElement("textarea");
	const svg = document.createElementNS("http://www.w3.org/2000/svg", "rect");
	const out = { metrics: {} };
	for (const name of names) {
		const descriptor = Object.getOwnPropertyDescriptor(Element.prototype, name);
		if (!descriptor) {
			out.metrics[name] = { missing: true };
			continue;
		}
		const getter = descriptor.get;
		const errors = [];
		for (const receiver of [
			null,
			{},
			document,
			document.createTextNode("x"),
			Object.create(Element.prototype),
			new Proxy(html, {}),
		]) {
			try {
				Reflect.apply(getter, receiver, []);
				errors.push("none");
			} catch (error) {
				errors.push(error.name);
			}
		}
		out.metrics[name] = {
			enumerable: descriptor.enumerable,
			configurable: descriptor.configurable,
			setter: typeof descriptor.set,
			name: getter.name,
			length: getter.length,
			prototype: Object.hasOwn(getter, "prototype"),
			values: [html[name], svg[name]],
			errors,
		};
	}
	out.rafErrors = [];
	for (const callback of [undefined, null, {}, 1, "x", Symbol("x")]) {
		try {
			requestAnimationFrame(callback);
			out.rafErrors.push("none");
		} catch (error) {
			out.rafErrors.push(error.name);
		}
	}
	return JSON.stringify(out);
})();
