(() => {
	const getter = (node, name) => {
		for (
			let prototype = Object.getPrototypeOf(node);
			prototype;
			prototype = Object.getPrototypeOf(prototype)
		) {
			const property = Object.getOwnPropertyDescriptor(prototype, name);
			if (property?.get) return property.get;
		}
		throw Error("Missing native getter");
	};
	const result = { ranges: [], getters: [] };
	for (const tag of ["input", "textarea"])
		for (const connected of [false, true])
			for (const method of ["moveBefore", "appendChild"]) {
				const top = document.createElement("div"),
					left = document.createElement("section"),
					right = document.createElement("section"),
					node = document.createElement(tag);
				top.append(left, right);
				if (connected) document.body.append(top);
				left.append(node);
				node.value = "abcd";
				const range = node.createValueRange(1, 3);
				let error = "none";
				try {
					if (method === "moveBefore") right.moveBefore(node, null);
					else right.appendChild(node);
				} catch (caught) {
					error = caught.name;
				}
				result.ranges.push([
					tag,
					connected,
					method,
					error,
					range.startOffset,
					range.endOffset,
					node.parentNode === right,
				]);
				top.remove();
			}
	for (const kind of ["option-selected", "radio-checked"]) {
		const left = document.createElement(
				kind === "option-selected" ? "select" : "section",
			),
			right = document.createElement(
				kind === "option-selected" ? "select" : "section",
			),
			node = document.createElement(
				kind === "option-selected" ? "option" : "input",
			);
		document.body.append(left, right);
		left.append(node);
		const field = kind === "option-selected" ? "selected" : "checked";
		if (field === "checked") {
			node.type = "radio";
			node.name = "group";
		}
		node[field] = true;
		const nativeGetter = getter(node, field);
		let calls = 0,
			error = "none";
		Object.defineProperty(node, field, {
			configurable: true,
			get() {
				calls++;
				throw Error("guest");
			},
		});
		try {
			right.moveBefore(node, null);
		} catch (caught) {
			error = caught.name;
		}
		result.getters.push([
			kind,
			error,
			calls,
			node.parentNode === right,
			nativeGetter.call(node),
		]);
		left.remove();
		right.remove();
	}
	return result;
})();
