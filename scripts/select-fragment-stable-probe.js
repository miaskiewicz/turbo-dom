// Fresh inert-document fragment controls for html5lib's select-context case.
() => {
	const cases = [
		["select-input-option", "select", "<input><option>"],
		["div-input-option", "div", "<input><option>"],
		["select-input-option-text", "select", "<input><option>x</option>"],
		[
			"select-textarea-option",
			"select",
			"<textarea>t</textarea><option>x</option>",
		],
		["select-option-input-option", "select", "<option>A<input><option>B"],
		["select-option-only", "select", "<option>A</option><option>B</option>"],
		[
			"select-nested-select",
			"select",
			"<select><option>x</option></select><option>y</option>",
		],
	];
	const dump = (node) => {
		if (node.nodeType === Node.TEXT_NODE)
			return { type: "text", value: node.data };
		if (node.nodeType === Node.COMMENT_NODE)
			return { type: "comment", value: node.data };
		if (node.nodeType !== Node.ELEMENT_NODE)
			throw new Error(`unexpected node type ${node.nodeType}`);
		return {
			type: "element",
			namespace: node.namespaceURI,
			localName: node.localName,
			attributes: Array.from(node.attributes, (attribute) => ({
				namespace: attribute.namespaceURI,
				name: attribute.name,
				value: attribute.value,
			})),
			children: Array.from(node.childNodes, dump),
		};
	};
	return cases.map(([id, context, html]) => {
		const doc = document.implementation.createHTMLDocument("fragment oracle");
		const element = doc.createElement(context);
		element.innerHTML = html;
		return {
			id,
			context,
			html,
			children: Array.from(element.childNodes, dump),
			serialized: element.innerHTML,
		};
	});
};
