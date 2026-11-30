(() => {
	const method = Element.prototype.checkVisibility,
		result = {};
	for (const kind of ["textAsElement", "elementWithoutPrototype"]) {
		const node =
			kind === "textAsElement"
				? document.createTextNode("x")
				: document.createElement("div");
		document.body.appendChild(node);
		Object.setPrototypeOf(
			node,
			kind === "textAsElement" ? Element.prototype : null,
		);
		const reads = [];
		try {
			result[kind] = {
				value: method.call(
					node,
					new Proxy(
						{},
						{
							get(_target, key) {
								reads.push(key);
								return false;
							},
						},
					),
				),
				reads,
			};
		} catch (error) {
			result[kind] = { error: error.name, message: error.message, reads };
		}
	}
	return result;
})();
