((win) => {
	const doc = win.document,
		rows = [];
	const make = () => {
		const root = doc.createElement("main");
		root.innerHTML =
			'<a id="a"><b id="b"></b><c id="c"><i id="i"></i></c></a><d id="d"><e id="e"></e></d><f id="f"></f>';
		return root;
	};
	const name = (node) => (node === null ? null : node.id || node.localName);
	for (const method of [
		"nextNode",
		"previousNode",
		"firstChild",
		"lastChild",
		"nextSibling",
		"previousSibling",
		"parentNode",
	])
		for (const decision of [1, 2, 3]) {
			const root = make(),
				calls = [];
			const walker = doc.createTreeWalker(root, 1, (node) => {
				calls.push(name(node));
				return node.id === "a" || node.id === "d" ? decision : 1;
			});
			walker.currentNode =
				method === "previousNode"
					? root.lastChild
					: method === "parentNode"
						? root.firstChild.firstChild
						: method === "previousSibling"
							? root.lastChild
							: method === "nextSibling"
								? root.firstChild
								: root;
			const values = [];
			for (let j = 0; j < 12; j++) {
				const node = walker[method]();
				values.push(name(node));
				if (node === null) break;
			}
			rows.push({
				method,
				decision,
				values,
				calls,
				current: name(walker.currentNode),
			});
		}
	{
		const root = make(),
			walker = doc.createTreeWalker(root, 1),
			outside = doc.createElement("aside");
		outside.innerHTML = '<u id="u"></u><v id="v"></v>';
		walker.currentNode = outside;
		rows.push({
			detached: [
				name(walker.nextNode()),
				name(walker.nextNode()),
				name(walker.nextNode()),
				name(walker.currentNode),
				name(walker.previousNode()),
			],
		});
	}
	{
		const root = make(),
			errors = [];
		let walker;
		walker = doc.createTreeWalker(root, 1, {
			get acceptNode() {
				try {
					walker.nextNode();
				} catch (error) {
					errors.push(error.name);
				}
				return () => 1;
			},
		});
		rows.push({ active: name(walker.nextNode()), errors });
	}
	{
		const root = make(),
			walker = doc.createTreeWalker(root, 1, () => {
				throw 7;
			});
		let thrown;
		try {
			walker.nextNode();
		} catch (error) {
			thrown = error;
		}
		rows.push({ thrown, current: name(walker.currentNode) });
	}
	{
		const root = make();
		let calls = 0;
		const walker = doc.createTreeWalker(root, 1, (node) => {
			calls++;
			if (node.id === "a") {
				node.remove();
				return 3;
			}
			return 1;
		});
		rows.push({
			mutation: name(walker.nextNode()),
			current: name(walker.currentNode),
			calls,
		});
	}
	{
		const root = make(),
			walker = doc.createTreeWalker(root, 1);
		let calls = 0;
		for (const key of ["firstChild", "nextSibling", "parentNode", "nodeType"])
			Object.defineProperty(root.firstChild, key, {
				get() {
					calls++;
					throw Error("guest");
				},
				configurable: true,
			});
		const next = walker.nextNode();
		rows.push({ private: name(next), next: name(walker.nextNode()), calls });
	}
	{
		const root = make(),
			walker = doc.createTreeWalker(root),
			errors = [];
		for (const value of [
			null,
			undefined,
			{},
			Object.create(win.Node.prototype),
		])
			try {
				walker.currentNode = value;
			} catch (error) {
				errors.push(error.name);
			}
		rows.push({ errors, current: name(walker.currentNode) });
	}
	return rows;
})(globalThis);
