(window, other) => {
	const document = window.document;
	const names = [
		["dir", "HTMLDirectoryElement"],
		["font", "HTMLFontElement"],
		["frame", "HTMLFrameElement"],
		["frameset", "HTMLFrameSetElement"],
		["param", "HTMLParamElement"],
		["unknown", "HTMLUnknownElement"],
	];
	const errors = (call) => {
		try {
			call();
			return null;
		} catch (error) {
			return error.name;
		}
	};
	const matrix = [];
	for (const [tag, name] of names) {
		const Type = window[name],
			Other = other[name],
			element = document.createElement(tag),
			descriptor = Object.getOwnPropertyDescriptor(Type, "prototype");
		matrix.push({
			tag,
			name,
			constructor: element.constructor === Type,
			prototype: Object.getPrototypeOf(element) === Type.prototype,
			tagName: Object.prototype.toString.call(element),
			parent:
				Object.getPrototypeOf(Type.prototype) === window.HTMLElement.prototype,
			ownHasInstance: Object.hasOwn(Type, Symbol.hasInstance),
			distinct: Type !== Other && Type.prototype !== Other.prototype,
			otherBrand: element instanceof Other,
			length: Type.length,
			prototypeDescriptor: [
				descriptor.writable,
				descriptor.enumerable,
				descriptor.configurable,
			],
			call: errors(() => Type()),
			construct: errors(() => new Type()),
			clone: [false, true].map((deep) => {
				const clone = element.cloneNode(deep);
				return [
					clone.constructor === Type,
					Object.getPrototypeOf(clone) === Type.prototype,
					clone !== element,
				];
			}),
		});
		const adopted = other.document.adoptNode(element);
		const imported = other.document.importNode(adopted, true);
		matrix.at(-1).adopt = [
			adopted === element,
			adopted instanceof Type,
			adopted instanceof Other,
		];
		matrix.at(-1).import = [
			imported instanceof Other,
			imported instanceof Type,
		];
	}
	const kinds = [];
	for (const tag of [
		"div",
		"bgsound",
		"isindex",
		"spacer",
		"applet",
		"blink",
		"keygen",
		"multicol",
		"nextid",
		"foo",
		"foo-bar",
		"foo-BAR",
		"font-face",
		"annotation-xml",
	]) {
		const element = document.createElementNS(
			"http://www.w3.org/1999/xhtml",
			tag,
		);
		kinds.push([
			tag,
			element instanceof window.HTMLUnknownElement,
			element instanceof window.HTMLElement,
		]);
	}
	const namespaces = [];
	for (const namespace of [
		null,
		"urn:other",
		"http://www.w3.org/2000/svg",
		"http://www.w3.org/1998/Math/MathML",
	])
		for (const [tag, name] of names) {
			const element = document.createElementNS(namespace, tag);
			namespaces.push([namespace, tag, element instanceof window[name]]);
		}
	const node = document.createElement("hi"),
		proto = Object.create(window.HTMLElement.prototype);
	Object.setPrototypeOf(node, proto);
	const custom = [false, true].map((deep) => {
		const copy = node.cloneNode(deep);
		return [
			proto.isPrototypeOf(copy),
			Object.getPrototypeOf(copy) === window.HTMLUnknownElement.prototype,
		];
	});
	const original = document.createElement("font");
	let calls = 0;
	for (const key of [
		"localName",
		"__ns",
		"namespaceURI",
		"ownerDocument",
		"__prefix",
	])
		Object.defineProperty(original, key, {
			configurable: true,
			get() {
				calls++;
				throw Error(key);
			},
		});
	let hostile;
	try {
		const clone = window.Node.prototype.cloneNode.call(original, true);
		hostile = [
			null,
			calls,
			Object.getPrototypeOf(clone) === window.HTMLFontElement.prototype,
		];
	} catch (error) {
		hostile = [error.name, calls, false];
	}
	const parsed = new window.DOMParser().parseFromString(
		'<html xmlns="http://www.w3.org/1999/xhtml"><dir/><font/><unknown/></html>',
		"application/xhtml+xml",
	);
	const xml = [...parsed.documentElement.children].map((element) => [
		element.localName,
		Object.getPrototypeOf(element) ===
			window[
				element.localName === "dir"
					? "HTMLDirectoryElement"
					: element.localName === "font"
						? "HTMLFontElement"
						: "HTMLUnknownElement"
			].prototype,
	]);
	const holder = document.createElement("div");
	holder.innerHTML =
		'<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" xml:lang="en"><use xlink:href="#test"/></svg><math><mi xml:lang="en">x</mi></math>';
	const attrs = (element) =>
		[...element.attributes].map((attr) => [
			attr.name,
			attr.prefix,
			attr.localName,
			attr.namespaceURI,
			attr.value,
		]);
	const svg = holder.firstElementChild,
		math = holder.lastElementChild.firstElementChild;
	const namespacesCloned = [
		attrs(svg),
		attrs(svg.cloneNode(true)),
		attrs(svg.firstElementChild),
		attrs(svg.cloneNode(true).firstElementChild),
		attrs(math),
		attrs(math.cloneNode(true)),
	];
	class CustomDir extends window.HTMLDirectoryElement {}
	window.customElements.define("clone-proof-dir", CustomDir, {
		extends: "dir",
	});
	const customDir = new CustomDir();
	return {
		matrix,
		kinds,
		namespaces,
		custom,
		hostile,
		xml,
		namespacesCloned,
		customDir: [
			customDir.localName,
			customDir instanceof CustomDir,
			customDir instanceof window.HTMLDirectoryElement,
		],
	};
};
