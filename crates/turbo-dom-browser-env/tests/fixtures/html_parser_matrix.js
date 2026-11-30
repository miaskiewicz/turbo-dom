(function (cases) {
	const NS = {
		svg: "http://www.w3.org/2000/svg",
		math: "http://www.w3.org/1998/Math/MathML",
	};

	function dump(root) {
		const lines = [];
		const indent = (depth) => `| ${"  ".repeat(depth)}`;
		const walk = (node, depth) => {
			if (node.nodeType === 1) {
				const ns =
					node.namespaceURI === NS.svg
						? "svg "
						: node.namespaceURI === NS.math
							? "math "
							: "";
				lines.push(`${indent(depth)}<${ns}${node.localName}>`);
				const attrs = [...node.attributes]
					.map((a) => [
						a.prefix ? `${a.prefix} ${a.localName}` : a.localName,
						a.value,
					])
					.sort((x, y) => (x[0] < y[0] ? -1 : x[0] > y[0] ? 1 : 0));
				for (const [name, value] of attrs)
					lines.push(`${indent(depth + 1)}${name}="${value}"`);
				if (ns === "" && node.localName === "template") {
					lines.push(`${indent(depth + 1)}content`);
					for (const child of node.content.childNodes) walk(child, depth + 2);
				}
				for (const child of node.childNodes) walk(child, depth + 1);
			} else if (node.nodeType === 3)
				lines.push(`${indent(depth)}"${node.data}"`);
			else if (node.nodeType === 8)
				lines.push(`${indent(depth)}<!-- ${node.data} -->`);
			else if (node.nodeType === 10) {
				lines.push(
					node.publicId || node.systemId
						? `${indent(depth)}<!DOCTYPE ${node.name} "${node.publicId}" "${node.systemId}">`
						: `${indent(depth)}<!DOCTYPE ${node.name}>`,
				);
			} else throw new Error(`unexpected node type ${node.nodeType}`);
		};
		for (const child of root.childNodes) walk(child, 0);
		return lines.join("\n");
	}
	return cases.map((row) => {
		let root;
		if (row.context) {
			const doc = document.implementation.createHTMLDocument("");
			const [prefix, local] = row.context.includes(" ")
				? row.context.split(" ")
				: [null, row.context];
			root = prefix
				? doc.createElementNS(NS[prefix], local)
				: doc.createElement(local);
			root.innerHTML = row.html;
		} else {
			root = new DOMParser().parseFromString(row.html, "text/html");
		}
		return {
			id: row.id,
			dump: dump(root),
			compatMode: row.context ? null : root.compatMode,
		};
	});
});
