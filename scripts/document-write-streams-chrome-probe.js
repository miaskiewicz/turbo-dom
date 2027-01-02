// Chrome-158 inline probe for document.write / document.writeln incremental
// parsing. Each case is a sequence of `document.open()` + any number of
// `document.write(chunk)` or `document.writeln(chunk)` calls + `document.close()`.
// The probe returns the html5lib-format tree dump of the finished document for
// each case, plus the literal chunks (so the Rust test can feed the same bytes
// through DocumentStream::{write,close}).
() => {
	const cases = [
		{
			id: "single-write",
			writes: [{ text: "<p id=a>hello</p>", newline: false }],
		},
		{
			id: "write-multi-call",
			writes: [
				{ text: "<p>", newline: false },
				{ text: "hi", newline: false },
				{ text: "</p>", newline: false },
			],
		},
		{
			id: "writeln-newline",
			writes: [{ text: "<p>a", newline: true }],
		},
		{
			id: "split-open-close",
			writes: [
				{ text: "<p id=a>abc", newline: false },
				{ text: "</p><span>b</span>", newline: false },
			],
		},
		{
			id: "split-tag-name",
			writes: [
				{ text: "<p i", newline: false },
				{ text: "d=split>ok</p>", newline: false },
			],
		},
		{
			id: "split-attribute-value",
			writes: [
				{ text: '<p class="hel', newline: false },
				{ text: 'lo-world">ok</p>', newline: false },
			],
		},
		{
			id: "split-utf16-surrogate",
			writes: [
				{ text: "<p id=u>\uD83D", newline: false },
				{ text: "\uDE00</p>", newline: false },
			],
		},
		{
			id: "doctype-then-content",
			writes: [{ text: "<!doctype html><p>x</p>", newline: false }],
		},
		{
			id: "empty-then-content",
			writes: [
				{ text: "", newline: false },
				{ text: "<p>only</p>", newline: false },
			],
		},
		{
			id: "writeln-of-tag",
			writes: [{ text: "<b>bold", newline: true }],
		},
		{
			id: "multi-writeln",
			writes: [
				{ text: "<p>one", newline: true },
				{ text: "two</p>", newline: true },
			],
		},
		{
			id: "write-numeric-entity",
			writes: [{ text: "<p>&#65;&amp;B</p>", newline: false }],
		},
		{
			id: "nested-elements-across-writes",
			writes: [
				{ text: "<div><p>", newline: false },
				{ text: "one", newline: false },
				{ text: "</p></div>", newline: false },
			],
		},
		{
			id: "second-doctype-ignored",
			writes: [
				{
					text: "<!doctype html><p>first</p><!doctype html><p>second</p>",
					newline: false,
				},
			],
		},
		{
			id: "comment-split",
			writes: [
				{ text: "<!--part a", newline: false },
				{ text: " and part b--><p>after</p>", newline: false },
			],
		},
		{
			id: "script-text-across-writes",
			writes: [
				{ text: "<script>", newline: false },
				{ text: 'alert("x")</scr', newline: false },
				{ text: "ipt><p>after</p>", newline: false },
			],
		},
	];
	const dump = (root) => {
		const lines = [];
		const indent = (depth) => `| ${"  ".repeat(depth)}`;
		const walk = (node, depth) => {
			switch (node.nodeType) {
				case Node.ELEMENT_NODE: {
					const ns =
						node.namespaceURI === "http://www.w3.org/2000/svg"
							? "svg "
							: node.namespaceURI === "http://www.w3.org/1998/Math/MathML"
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
					break;
				}
				case Node.TEXT_NODE:
					lines.push(`${indent(depth)}"${node.data}"`);
					break;
				case Node.COMMENT_NODE:
					lines.push(`${indent(depth)}<!-- ${node.data} -->`);
					break;
				case Node.DOCUMENT_TYPE_NODE:
					lines.push(
						node.publicId || node.systemId
							? `${indent(depth)}<!DOCTYPE ${node.name} "${node.publicId}" "${node.systemId}">`
							: `${indent(depth)}<!DOCTYPE ${node.name}>`,
					);
					break;
				default:
					throw new Error(`unexpected node type ${node.nodeType}`);
			}
		};
		for (const child of root.childNodes) walk(child, 0);
		return lines.join("\n");
	};
	// JSON cannot represent unpaired UTF-16 surrogates, so we emit each chunk as
	// an array of numeric code units. The Rust test consumes them directly with
	// DocumentStream::write (which takes `&[u16]`).
	const unitsOf = (text) => {
		const units = new Array(text.length);
		for (let i = 0; i < text.length; i += 1) units[i] = text.charCodeAt(i);
		return units;
	};
	return cases.map((kase) => {
		document.open();
		for (const chunk of kase.writes) {
			if (chunk.newline) document.writeln(chunk.text);
			else document.write(chunk.text);
		}
		document.close();
		return {
			id: kase.id,
			writes: kase.writes.map((chunk) => ({
				units: unitsOf(chunk.text),
				newline: chunk.newline,
			})),
			dump: dump(document),
			compatMode: document.compatMode,
		};
	});
};
