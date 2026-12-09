(async () => {
	"use strict";
	const out = { walkers: [], iterators: [], callbacks: [] };
	const template = document.createElement("div");
	template.id = "root";
	template.innerHTML =
		'<a id="a">t<b id="b"><i id="i"></i></b><span id="s"><!--c--></span></a><p id="p"><em id="e">q</em></p><u id="u"></u>';
	const label = (node) =>
		node === null
			? null
			: node.nodeType === 1
				? node.id
				: `${node.nodeType}:${node.nodeValue}`;
	const nodesOf = (root) => {
		const nodes = [],
			pending = [root];
		while (pending.length) {
			const node = pending.shift();
			nodes.push(node);
			pending.unshift(...node.childNodes);
		}
		return nodes;
	};
	const filters = [
		null,
		() => 1,
		(node) => (node.id === "a" ? 3 : 1),
		(node) => (node.id === "a" ? 2 : 1),
		() => 3,
		(node) => (node.id === "b" ? 2 : node.nodeType === 1 ? 3 : 1),
	];
	const masks = [0xffffffff, 1, 4, 0];
	const methods = [
		"nextNode",
		"previousNode",
		"firstChild",
		"lastChild",
		"nextSibling",
		"previousSibling",
		"parentNode",
	];
	for (let f = 0; f < filters.length; f++)
		for (const mask of masks) {
			for (let position = 0; position < nodesOf(template).length; position++)
				for (const method of methods) {
					const root = template.cloneNode(true),
						nodes = nodesOf(root);
					const walker = document.createTreeWalker(root, mask, filters[f]);
					walker.currentNode = nodes[position];
					const values = [];
					for (let step = 0; step < 3; step++)
						values.push(label(walker[method]()));
					out.walkers.push([
						f,
						mask,
						position,
						method,
						values,
						label(walker.currentNode),
					]);
				}
			for (let pattern = 0; pattern < 4; pattern++) {
				const root = template.cloneNode(true),
					iterator = document.createNodeIterator(root, mask, filters[f]),
					values = [];
				for (let step = 0; step < 24; step++)
					values.push(
						label(
							iterator[
								pattern === 0 ||
								(pattern === 1 && step < 12) ||
								(pattern === 2 && step % 3 !== 0) ||
								(pattern === 3 && step % 3 === 0)
									? "nextNode"
									: "previousNode"
							](),
						),
					);
				out.iterators.push([
					f,
					mask,
					pattern,
					values,
					label(iterator.referenceNode),
					iterator.pointerBeforeReferenceNode,
				]);
			}
		}
	for (const kind of ["createNodeIterator", "createTreeWalker"]) {
		const root = template.cloneNode(true),
			receivers = [];
		const callback = function () {
			receivers.push(
				this === callback
					? "callback"
					: this === undefined
						? "undefined"
						: this === globalThis
							? "global"
							: typeof this,
			);
			return 1;
		};
		const iterator = document[kind](root, 0xffffffff, callback);
		iterator.nextNode();
		out.callbacks.push([kind, "receiver", receivers]);
		let nested = "",
			entered = false,
			recursive;
		const filter = () => ({
			valueOf() {
				if (!entered) {
					entered = true;
					try {
						recursive.nextNode();
						nested = "allowed";
					} catch (error) {
						nested = error.name;
					}
				}
				return 1;
			},
		});
		recursive = document[kind](root, 0xffffffff, filter);
		out.callbacks.push([
			kind,
			"coercion reentry",
			label(recursive.nextNode()),
			nested,
		]);
		try {
			const all = document[kind](root, 0xffffffff, document.all);
			out.callbacks.push([kind, "HTMLDDA", "created", label(all.nextNode())]);
		} catch (error) {
			out.callbacks.push([kind, "HTMLDDA", error.name]);
		}
	}
	return JSON.stringify(out);
})();
